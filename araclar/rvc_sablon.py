"""RVC v2 üretecinin ağırlıksız ONNX şablonları (40k/48k/32k). Ağırlıklar çalışma anında eklenir."""
import sys,os,math,time,numpy as np,torch,onnx
from onnx import numpy_helper
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import rvcnet
from rvcnet import F
U,T=98,24  # kodlayıcının gördüğü ve sese çevrilen 10 ms'lik kareler
def src_forward(s,f0,upp):  # gürültü dışarıdan gelir: çizge bütünüyle ekran kartında kalır
    f0=f0.unsqueeze(-1); rad=f0/s.sr*torch.arange(1,upp+1,dtype=f0.dtype)
    r2=rad[...,-1:]; r2=r2-torch.floor(r2+0.5); acc=torch.cumsum(r2,1); acc=acc-torch.floor(acc)
    rad=rad+F.pad(acc,(0,0,1,-1)); sine=torch.sin(2*math.pi*rad)*0.1
    uv=(f0>0).to(f0.dtype)
    x=sine*uv+(uv*0.003+(1-uv)*0.1/3)*s.gur.view(1,-1,upp)
    return torch.tanh(s.l_linear(x.reshape(1,-1,1))).transpose(1,2)
rvcnet.Source.forward=src_forward
class W(torch.nn.Module):
    def __init__(s,n): super().__init__(); s.n=n
    def forward(s,phone,pitch,pitchf,sid,rnd,gur):
        s.n.dec.m_source.gur=gur; return s.n(phone,pitch,pitchf,sid,rnd)
import onnxruntime as ort
def girdi(upp,r=np.random.default_rng(0)):
    return dict(phone=r.standard_normal((1,U,768)).astype('f4')*.3,pitch=np.full((1,U),90,'i8'),pitchf=np.full((1,T),220,'f4'),sid=np.array([0],'i8'),rnd=r.standard_normal((1,192,U)).astype('f4'),gur=r.standard_normal((1,T*upp)).astype('f4'))
for sr in (32000,40000,48000):
    torch.manual_seed(0); net=rvcnet.RVC(sr,2,**rvcnet.CONFIGS[sr]).eval(); [p.data.add_(torch.randn_like(p)*1e-3) for p in net.parameters()]; sd=net.state_dict(); upp=sr//100
    i=girdi(upp); a=tuple(torch.from_numpy(v) for v in i.values()); tmp=f'tam{sr}.onnx'
    with torch.no_grad():
        ref=W(net)(*a).numpy()
        torch.onnx.export(W(net),a,tmp,input_names=list(i),output_names=['audio'],opset_version=17,dynamo=False,do_constant_folding=False)
    m=onnx.load(tmp); ad=[t.name for t in m.graph.initializer]
    agir=[t for t in m.graph.initializer if t.name.startswith('n.')]
    eks=[k for k in sd if "n."+k not in ad]; print(sr,"agirlik",len(agir),"durum",len(sd),"eksik",eks[:4],"kalan",[k for k in ad if not k.startswith("n.")][:4])
    kalan=[t for t in m.graph.initializer if not t.name.startswith('n.')]
    full=[onnx.TensorProto.FromString(t.SerializeToString()) for t in agir]
    del m.graph.initializer[:]; m.graph.initializer.extend(kalan)
    for n in m.graph.node: n.doc_string=''
    del m.graph.value_info[:]
    b=m.SerializeToString(); open(f'rvc{sr//1000}k.onnx','wb').write(b)
    # birleştirme: protobuf'ta art arda eklenen graph alanları birleşir
    ek=onnx.ModelProto(); ek.graph.initializer.extend(full); bb=b+ek.SerializePartialToString()
    s=ort.InferenceSession(bb,providers=['CPUExecutionProvider']); y=s.run(None,i)[0]
    print('  şablon',len(b)//1024,'KB, çıktı',y.shape,'fark',float(np.abs(y-ref).max()),'ölçek',float(np.abs(ref).max()))
    so=ort.SessionOptions(); so.enable_mem_pattern=False; so.log_severity_level=3
    g=ort.InferenceSession(bb,so,providers=[('DmlExecutionProvider',{'device_id':1})]); z=g.run(None,i)[0]; t=[]
    for _ in range(40): time.sleep(.03); q=time.perf_counter(); g.run(None,i); t.append((time.perf_counter()-q)*1e3)
    t.sort(); print('  GPU fark',float(np.abs(z-ref).max()),'süre %.1f ms (p95 %.1f)'%(t[20],t[37]),flush=True)
    os.remove(tmp)
