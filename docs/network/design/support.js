// a small stand-in, for looking at the screens on this computer only
class DCLogic{constructor(p){this.props=p||{}}setState(f){const o=typeof f==='function'?f(this.state):f;if(o)Object.assign(this.state={...this.state},o);if(!this.q){this.q=1;queueMicrotask(()=>{this.q=0;this.draw()})}}forceUpdate(){this.setState(null)}}
document.addEventListener('DOMContentLoaded',()=>{
const src=document.querySelector('script[data-dc-script]'),dc=document.querySelector('x-dc'),h=dc.querySelector('helmet');document.head.append(...h.childNodes);h.remove();
const defs=JSON.parse(src.getAttribute('data-props')||'{}'),q=Object.fromEntries(new URLSearchParams(location.search)),props={};for(const k in defs)if(k[0]!=='$'){props[k]=q[k]??defs[k].default;if(props[k]==='true')props[k]=true}
const C=new Function('DCLogic',src.textContent+';return Component')(DCLogic);
const c=window.app=new C(props),tpl=dc.cloneNode(true),root=document.createElement('div');dc.replaceWith(root);
const look=(p,s)=>{p=p.trim();if(p==='true')return true;if(p==='false')return false;return p.split('.').reduce((o,k)=>o==null?undefined:o[k],s)};
const val=(t,s)=>{const m=t.match(/^\{\{([^}]*)\}\}$/);if(m)return look(m[1],s);return t.replace(/\{\{([^}]*)\}\}/g,(_,p)=>look(p,s)??'')};
const make=(n,s,out)=>{if(n.nodeType===3){const t=n.data.includes('{{')?String(val(n.data,s)??''):n.data;if(t.trim()||!t.includes('\n'))out.append(document.createTextNode(t));return}if(n.nodeType!==1)return;const t=n.localName;
if(t==='sc-for'){(val(n.getAttribute('list'),s)||[]).forEach((x,i)=>{const z=Object.create(s);z[n.getAttribute('as')]=x;z.$index=i;n.childNodes.forEach(k=>make(k,z,out))});return}
if(t==='sc-if'){if(val(n.getAttribute('value'),s))n.childNodes.forEach(k=>make(k,s,out));return}
const e=document.createElementNS(n.namespaceURI,n.localName);e._on={};for(const a of n.attributes){const v=val(a.value,s),k=a.name;if(k==='ref'){e._ref=v;continue}if(/^on/.test(k)){if(v)e._on[{ondoubleclick:'dblclick'}[k]||k.slice(2)]=v;continue}if(k.startsWith('hint-')||v===false&&!k.startsWith('aria')||v==null)continue;if(k==='value')e._val=v;e.setAttribute(k,v===true&&!k.startsWith('aria')?'':v)}
n.childNodes.forEach(k=>make(k,s,e));out.append(e)};
const hear=(e)=>{for(const t in e._on){e._has=e._has||{};if(!e._has[t]){e._has[t]=1;e.addEventListener(t,(v)=>{const f=e._on[t];if(f)f(v)},t==='wheel'?{passive:true}:undefined)}}};
const born=(e)=>{if(e.nodeType!==1)return;hear(e);if(e._val!==undefined)e.value=e._val;e.childNodes.forEach(born);if(e._ref)refs.push(()=>e._ref(e))};let refs=[];
const key=(n)=>n.nodeType===1?n.localName+'|'+(n.getAttribute('data-id')||n.id||''):'#';
const same=(o,n)=>{if(o.nodeType===3){if(o.data!==n.data)o.data=n.data;return}for(const a of [...o.attributes])if(!n.hasAttribute(a.name))o.removeAttribute(a.name);const kept=o.style&&[o.style.translate,o.style.opacity];for(const a of n.attributes)if(o._raw?.[a.name]!==a.value){o.setAttribute(a.name,a.value);if(a.name==='style'&&o.dataset.id&&kept){o.style.translate=kept[0];o.style.opacity=kept[1]}}o._raw=Object.fromEntries([...n.attributes].map(a=>[a.name,a.value]));o._on=n._on;hear(o);if(n._val!==undefined&&o.value!==String(n._val))o.value=n._val;kids(o,n)};
const kids=(o,n)=>{const pool=new Map();for(const k of [...o.childNodes]){const t=key(k);(pool.get(t)||pool.set(t,[]).get(t)).push(k)}let at=o.firstChild;for(const k of [...n.childNodes]){const got=(pool.get(key(k))||[]).shift();if(got){same(got,k);if(got===at)at=at.nextSibling;else o.insertBefore(got,at)}else{o.insertBefore(k,at);born(k)}}for(const l of pool.values())l.forEach(k=>k.remove())};
c.draw=()=>{const f=document.createElement('div'),v=c.renderVals();tpl.childNodes.forEach(k=>make(k,v,f));kids(root,f);refs.splice(0).forEach(x=>x());c.componentDidUpdate&&c.componentDidUpdate()};
c.draw();c.componentDidMount&&c.componentDidMount();});
