"""One exact pinned upstream Spring sample; corrected inputs are derived explicitly."""
import hashlib
from pathlib import Path
H=Path(__file__).resolve().parent
def sha(p):
    with open(p,'rb')as f:return hashlib.file_digest(f,'sha256').hexdigest()
F=H.parents[1]/'crates/indexer/tests/registry_fixtures/shop'
NAMES=('OrderEvents.java','OrderService.java','AuditListener.java','ShippingListener.java','TxListener.java','LegacyListener.java')
BASE='package shop; import org.springframework.context.ApplicationEvent; public class DomainEvent extends ApplicationEvent { public DomainEvent(){super(new Object());} }\n'
def original():return {'shop/'+n:(F/n).read_text()for n in NAMES}
def corrected():
    x=original();n='shop/OrderEvents.java';old='class OrderCancelledEvent { }';assert x[n].count(old)==1
    x[n]=x[n].replace(old,'class OrderCancelledEvent extends DomainEvent { }');x['shop/DomainEvent.java']=BASE
    return x
def put(root,files):
    for k,v in files.items():
        p=root/k;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(v)
