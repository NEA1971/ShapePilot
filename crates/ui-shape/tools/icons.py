#!/usr/bin/env python3
# Converts Lucide SVG icons (ISC licence) into stroked polylines for the ShapePilot interface.
import re, math, sys, xml.etree.ElementTree as ET
# Usage: python3 icons.py <lucide checkout>/icons <output .rs>
# The icon names are listed in icons.txt next to this script; `sp-*` icons are ShapePilot's own.
import os
ICON_DIR=sys.argv[1]
names=open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'icons.txt')).read().split()
CUSTOM={
 'sp-bold':['<path d="M7 4h6a4 4 0 0 1 0 8H7z"/>','<path d="M7 12h7a4 4 0 0 1 0 8H7z"/>'],
 'sp-flip':['<path d="M12 3v2M12 9v2M12 13v2M12 19v2"/>','<path d="M9 6L3 12l6 6z"/>','<path d="M15 6l6 6-6 6z"/>'],
 'sp-arc':['<path d="M4 18a10 10 0 0 1 16 0"/>','<circle cx="4" cy="18" r="1"/>','<circle cx="20" cy="18" r="1"/>'],
 'sp-polyline':['<path d="M3 18l5-9 6 5 7-9"/>'],
 'sp-flip-v':['<path d="M3 12h2M9 12h2M13 12h2M19 12h2"/>','<path d="M6 9l6-6 6 6z"/>','<path d="M6 15l6 6 6-6z"/>'],
 'sp-offset':['<rect x="3" y="3" width="18" height="18" rx="4"/>','<rect x="8" y="8" width="8" height="8" rx="1"/>'],
 'sp-intersect':['<path d="M4 4l16 16"/>','<path d="M20 4L4 20"/>','<circle cx="12" cy="12" r="2.5"/>'],
 'sp-cline-2p':['<path d="M2 20L22 4"/>','<circle cx="7" cy="16" r="2"/>','<circle cx="17" cy="8" r="2"/>'],
 'sp-cline-angle':['<path d="M3 19h18"/>','<path d="M5 19L20 5"/>','<path d="M12 19A7 7 0 0 0 10.1 14.2"/>','<circle cx="5" cy="19" r="1.5"/>'],
 'sp-cline-h':['<path d="M2 12h20"/>','<circle cx="12" cy="12" r="2"/>'],
 'sp-cline-v':['<path d="M12 2v20"/>','<circle cx="12" cy="12" r="2"/>'],
 'sp-cline-par':['<path d="M2 15L15 2"/>','<path d="M9 22L22 9"/>','<path d="M9.5 9.5l5 5"/>'],
 'sp-cad-par':['<path d="M3 15L15 3"/>','<path d="M9 21L21 9"/>','<path d="M9 9l6 6"/>','<path d="M15 11.5V15h-3.5"/>'],
 'sp-cad-trim':['<path d="M8 3v18"/>','<path d="M3 12h5"/>','<path d="M12 12h2M17 12h2"/>','<path d="M13 5l5 4M18 5l-5 4"/>'],
 'sp-cad-extend':['<path d="M20 3v18"/>','<path d="M3 12h6"/>','<path d="M12 12h5"/>','<path d="M14 9l3 3-3 3"/>'],
 'sp-cad-round':['<path d="M4 20v-6A10 10 0 0 1 14 4h6"/>','<path d="M4 8V4h4"/>'],
 'sp-cad-bevel':['<path d="M4 20v-7l9-9h7"/>','<path d="M4 8V4h4"/>'],
 'sp-dim-aligned':['<path d="M4 20L20 4"/>','<path d="M4 15v5h5"/>','<path d="M15 4h5v5"/>'],
 'sp-dim-angle':['<path d="M4 4v16h16"/>','<path d="M4 9a11 11 0 0 1 11 11"/>','<path d="M4 9l3.5-1.5"/>','<path d="M4 9l2.5 2.5"/>','<path d="M15 20l1.5-3.5"/>','<path d="M15 20l-2.5-2.5"/>'],
 'sp-dim-chain':['<path d="M3 6v12M12 6v12M21 6v12"/>','<path d="M3 12h18"/>','<path d="M5 10l-2 2 2 2M19 10l2 2-2 2"/>','<path d="M10 10l2 2-2 2M14 10l-2 2 2 2"/>'],
 'sp-dim-base':['<path d="M4 4v16"/>','<path d="M4 8h9M13 6v14"/>','<path d="M4 14h16M20 12v8"/>','<path d="M6 6L4 8l2 2M6 12l-2 2 2 2"/>'],
 'sp-cline-bis':['<path d="M3 20h18"/>','<path d="M3 20L15 4"/>','<path d="M3 20L21 11"/>'],
 'sp-clines':['<path d="M2 18L22 6"/>','<path d="M2 6L22 18"/>','<path d="M8 2v20"/>'],
 'sp-superscript':['<path d="m4 19 8-8"/>','<path d="m12 19-8-8"/>','<path d="M16 4h4v3h-4v3h4"/>'],
 'sp-subscript':['<path d="m4 5 8 8"/>','<path d="m12 5-8 8"/>','<path d="M16 13h4v3h-4v3h4"/>'],
 'sp-text-path':['<path d="M3 20c3-6 15-6 18 0"/>','<path d="M8 13l3-8 3 8"/>','<path d="M9.2 10h3.6"/>'],
 'sp-connector':['<rect x="2" y="3" width="6" height="6" rx="1"/>','<rect x="16" y="15" width="6" height="6" rx="1"/>','<path d="M8 6h4v12h4"/>'],
 'sp-interface':['<path d="M2 8h7v8h-7z"/>','<path d="M15 8h7v8h-7z"/>','<path d="M9 12h6"/>','<path d="M5 10.5l1-.5v4"/>','<path d="M18 10.5l1-.5v4"/>'],
 'sp-jump-connector':['<rect x="2" y="3" width="6" height="6" rx="1"/>','<rect x="16" y="15" width="6" height="6" rx="1"/>','<path d="M8 6h4"/>','<path d="M10 4l2 2-2 2"/>','<path d="M12 18h4"/>','<path d="M14 16l2 2-2 2"/>'],
}
num=re.compile(r'[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?')
class Scan:
    def __init__(s,d): s.d=d; s.i=0
    def ws(s):
        while s.i<len(s.d) and s.d[s.i] in ' ,\n\t': s.i+=1
    def done(s): s.ws(); return s.i>=len(s.d)
    def peek_cmd(s):
        s.ws(); return s.i<len(s.d) and s.d[s.i].isalpha()
    def cmd(s): s.ws(); c=s.d[s.i]; s.i+=1; return c
    def num(s):
        s.ws(); m=num.match(s.d,s.i)
        if not m: raise SystemExit('bad num at %r'%s.d[s.i:s.i+10])
        s.i=m.end(); return float(m.group(0))
    def flag(s):
        s.ws(); c=s.d[s.i]; s.i+=1; return int(c)
def arc_pts(x1,y1,rx,ry,phi,fa,fs,x2,y2):
    if rx==0 or ry==0: return [(x2,y2)]
    phi=math.radians(phi); c,s=math.cos(phi),math.sin(phi)
    dx,dy=(x1-x2)/2,(y1-y2)/2
    x1p=c*dx+s*dy; y1p=-s*dx+c*dy
    rx,ry=abs(rx),abs(ry)
    lam=x1p**2/rx**2+y1p**2/ry**2
    if lam>1: rx*=math.sqrt(lam); ry*=math.sqrt(lam)
    num_=rx*rx*ry*ry-rx*rx*y1p*y1p-ry*ry*x1p*x1p
    den=rx*rx*y1p*y1p+ry*ry*x1p*x1p
    co=math.sqrt(max(0,num_/den)) if den else 0
    if fa==fs: co=-co
    cxp=co*rx*y1p/ry; cyp=-co*ry*x1p/rx
    cx=c*cxp-s*cyp+(x1+x2)/2; cy=s*cxp+c*cyp+(y1+y2)/2
    def ang(ux,uy,vx,vy):
        a=math.atan2(ux*vy-uy*vx,ux*vx+uy*vy); return a
    t1=ang(1,0,(x1p-cxp)/rx,(y1p-cyp)/ry)
    dt=ang((x1p-cxp)/rx,(y1p-cyp)/ry,(-x1p-cxp)/rx,(-y1p-cyp)/ry)
    if not fs and dt>0: dt-=2*math.pi
    elif fs and dt<0: dt+=2*math.pi
    n=max(2,int(abs(dt)/(math.pi/16))+1)
    out=[]
    for i in range(1,n+1):
        t=t1+dt*i/n
        out.append((cx+rx*math.cos(t)*c-ry*math.sin(t)*s, cy+rx*math.cos(t)*s+ry*math.sin(t)*c))
    return out
def cubic(p0,p1,p2,p3,n=12):
    out=[]
    for i in range(1,n+1):
        t=i/n;u=1-t
        out.append((u**3*p0[0]+3*u*u*t*p1[0]+3*u*t*t*p2[0]+t**3*p3[0],u**3*p0[1]+3*u*u*t*p1[1]+3*u*t*t*p2[1]+t**3*p3[1]))
    return out
def path(d):
    sc=Scan(d); cmd=None; x=y=0; sx=sy=0; polys=[]; cur=None
    while not sc.done():
        if sc.peek_cmd(): cmd=sc.cmd()
        C=cmd
        if C in 'Mm':
            a,b=sc.num(),sc.num()
            if C=='m' and cur is not None: a+=x;b+=y
            x,y=a,b; sx,sy=x,y; cur=[(x,y)]; polys.append([cur,False])
            cmd='L' if C=='M' else 'l'; continue
        if C in 'Zz':
            if polys: polys[-1][1]=True
            x,y=sx,sy; cur=[(x,y)]; polys.append([cur,False]); cmd=None; continue
        if C in 'Ll':
            a,b=sc.num(),sc.num()
            if C=='l': a+=x;b+=y
            x,y=a,b; cur.append((x,y))
        elif C in 'Hh':
            a=sc.num(); x=a+x if C=='h' else a; cur.append((x,y))
        elif C in 'Vv':
            b=sc.num(); y=b+y if C=='v' else b; cur.append((x,y))
        elif C in 'Cc':
            v=[sc.num() for _ in range(6)]
            if C=='c': v=[v[0]+x,v[1]+y,v[2]+x,v[3]+y,v[4]+x,v[5]+y]
            cur+=cubic((x,y),(v[0],v[1]),(v[2],v[3]),(v[4],v[5])); x,y=v[4],v[5]
        elif C in 'Aa':
            rx,ry,phi=sc.num(),sc.num(),sc.num(); fa,fs=sc.flag(),sc.flag(); a,b=sc.num(),sc.num()
            if C=='a': a+=x;b+=y
            cur+=arc_pts(x,y,rx,ry,phi,fa,fs,a,b); x,y=a,b
        else: raise SystemExit('cmd %r'%C)
    return [(p,c) for p,c in polys if len(p)>1]
def ellipse(cx,cy,rx,ry):
    n=max(8,int(max(rx,ry)*6)); return [([(cx+rx*math.cos(2*math.pi*k/n),cy+ry*math.sin(2*math.pi*k/n)) for k in range(n)],True)]
def rect(x,y,w,h,rx):
    if rx<=0: return [([(x,y),(x+w,y),(x+w,y+h),(x,y+h)],True)]
    rx=min(rx,w/2,h/2); pts=[]
    for (cx,cy,a0) in [(x+w-rx,y+rx,-90),(x+w-rx,y+h-rx,0),(x+rx,y+h-rx,90),(x+rx,y+rx,180)]:
        for k in range(5):
            a=math.radians(a0+k*22.5); pts.append((cx+rx*math.cos(a),cy+rx*math.sin(a)))
    return [(pts,True)]
def elems(el):
    tag=el.tag.split('}')[-1]; g=lambda k,d=0: float(el.get(k,d))
    if tag=='path': return path(el.get('d'))
    if tag=='line': return [([(g('x1'),g('y1')),(g('x2'),g('y2'))],False)]
    if tag=='circle':
        r=g('r'); 
        return ellipse(g('cx'),g('cy'),max(r,0.3),max(r,0.3))
    if tag=='ellipse': return ellipse(g('cx'),g('cy'),g('rx'),g('ry'))
    if tag=='rect': return rect(g('x'),g('y'),g('width'),g('height'),g('rx',el.get('ry',0)))
    if tag in('polyline','polygon'):
        v=[float(t) for t in num.findall(el.get('points'))]; return [(list(zip(v[::2],v[1::2])),tag=='polygon')]
    return []
out=[]
def emit(name, els):
    ps=[]
    for e in els: ps+=elems(e)
    body=',\n        '.join('IconPath { closed: %s, pts: &[%s] }'%('true' if c else 'false', ', '.join('[%.2f, %.2f]'%p for p in pts)) for pts,c in ps)
    out.append('    ("%s", &[\n        %s,\n    ]),'%(name,body))
for n in names:
    root=ET.parse(f'{ICON_DIR}/{n}.svg').getroot()
    emit(n,[e for e in root.iter() if e is not root])
for n,parts in CUSTOM.items():
    emit(n,[ET.fromstring(p) for p in parts])
src='''// Generated from Lucide icons (ISC, https://lucide.dev, see ATTRIBUTION.md) and ShapePilot's
// own `sp-*` icons by crates/ui-shape/tools/icons.py. 24 × 24 units, stroked with width 2.
// Do not edit by hand.

/// One stroked polyline of an icon, in 24 × 24 icon units.
pub(crate) struct IconPath {
    pub(crate) closed: bool,
    pub(crate) pts: &'static [[f32; 2]],
}

/// `(name, paths)` for every icon the interface uses.
pub(crate) const ICONS: &[(&str, &[IconPath])] = &[
'''+'\n'.join(out)+'\n];\n'
open(sys.argv[2],'w').write(src)
print(len(out),'icons', len(src),'bytes')
