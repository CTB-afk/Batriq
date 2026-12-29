import re,pathlib
from film import film,R
K=pathlib.Path(r"C:/Users/ctbafk/.codex/visualizations/2026/12/24/01a2a82b-50e3-7630-ad83-d70bb6390213/Batriq-Studio-Kit/Library/Team/SVG")
s=open('main.tpl',encoding='utf8').read()
def sym(m,p):
    t=(K/f'{m}-{p}.svg').read_text(encoding='utf8'); b=re.search(r'<svg[^>]*>(.*)</svg>',t,re.S).group(1)
    b=re.sub(r'<(path|circle|ellipse|rect|line)\b([^>]*?)/>',r'<\1\2></\1>',b)
    return f'<symbol id="{m}-{p}" viewBox="0 0 100 100">{b}</symbol>'
poses=[(m,p) for m in ('claude','chatgpt','gemini') for p in ('idle','work','wait','give','take','worry','sleep')]+[('batriq','idle'),('batriq','give'),('batriq','wait')]
sheet='<svg width="0" height="0" aria-hidden="true" style="position: absolute">'+''.join(sym(*x) for x in poses)+'</svg>'
a=s.index('<svg width="{{m.size}}"'); b=s.index('</svg>',a)+6
s=s[:a]+'<svg class="{{m.sway}}" width="{{m.size}}" height="{{m.size}}" data-pose="{{m.pose}}" aria-hidden="true"><use href="{{m.pose}}"></use></svg>'+s[b:]
a=s.index('<svg width="66" height="66"'); b=s.index('</svg>',a)+6
s=s[:a]+'<svg width="78" height="78" data-pose="{{hub.pose}}" aria-hidden="true"><use href="{{hub.pose}}"></use></svg>'+s[b:]
s=s.replace('<header class="bar"',sheet+'\n<header class="bar"',1)
def art(n,style):
    t=(R/f'{n}.svg').read_text(encoding='utf8'); t=re.sub(r'<(path|circle|ellipse|rect|line)\b([^>]*?)/>',r'<\1\2></\1>',t); return re.sub(r'<svg xmlns="[^"]*" width="\d+" height="\d+"',f'<svg aria-hidden="true" style="{style}"',t,count=1)
s=s.replace('__EMPTY__',art('empty','width: min(560px, 86%); height: auto; margin-bottom: 18px')).replace('__OFFLINE__',art('offline','width: 92px; height: 46px; flex: none'))
open('project/Main.dc.html','w',encoding='utf8',newline='\n').write(s.replace('__LOGIC__',open('logic.js',encoding='utf8').read().rstrip().replace('__FILM__',film())))
