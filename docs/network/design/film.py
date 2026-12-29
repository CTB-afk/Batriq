# every frame of the kit's Network poses, kept once: the parts that never change, and the few numbers that do
import re,json,pathlib
R=pathlib.Path(__file__).parent/'project/kit'
N=re.compile(r'(?<![#\w])-?\d+(?:\.\d+)?(?:e-?\d+)?')
def short(m):
    v=round(float(m.group()),2); return str(int(v)) if v==int(v) else str(v)
def film():
    st={s['name']:s for s in json.loads((R/'states.json').read_text(encoding='utf8'))['states']}; words=[]; at={}; out={}
    def word(t):
        if t not in at: at[t]=len(words); words.append(t)
        return at[t]
    for c in ('claude','chatgpt','gemini','batriq'):
        for p,s in st.items():
            F=[]
            for i in range(16):
                t=(R/f'{c}/{p}/svg/{i:02}.svg').read_text(encoding='utf8'); t=re.search(r'<svg[^>]*>(.*)</svg>',t,re.S).group(1)
                F.append([N.sub(short,x) for x in re.findall(r'<[^>]+>',t)])
            shapes=[]; frames=[None]*16; by={}
            for i,f in enumerate(F): by.setdefault('\n'.join(N.sub('~',x) for x in f),[]).append(i)
            for k,I in by.items():
                ids=[]; vals={i:[] for i in I}
                for j in range(len(F[I[0]])):
                    nums=[N.findall(F[i][j]) for i in I]; moves=[len(set(z))>1 for z in zip(*nums)]; q=iter(range(len(moves)))
                    ids.append(word(N.sub(lambda m:'~' if moves[next(q)] else m.group(),F[I[0]][j])))
                    for i,n in zip(I,nums): vals[i]+=[float(v) if '.' in v else int(v) for v,m in zip(n,moves) if m]
                for i in I: frames[i]=[len(shapes),*vals[i]]
                shapes.append(ids)
            out[f'{c}-{p}']=[s['frameMs'],int(s['loop']),s['staticFrame'],shapes,frames]
            for i in range(16):
                v=iter(frames[i][1:]); got=re.sub('~',lambda m:format(next(v),'g') if False else str(next(v)),''.join(words[a] for a in shapes[frames[i][0]])); assert got==''.join(F[i]),(c,p,i)
    return json.dumps([words,out],separators=(',',':'),ensure_ascii=False)
if __name__=='__main__': print(len(film()))
