from pathlib import Path
import hashlib,json,struct,zlib
R=Path.cwd(); V=R/'target/verification'
P='next89-transport'
def write(path,data):
    path.parent.mkdir(parents=True,exist_ok=True)
    path.write_bytes(data if isinstance(data,bytes) else data.encode('utf-8'))
def jwrite(path,obj): write(path,json.dumps(obj,ensure_ascii=False,indent=2)+'\n')
def png(pixels):
    def chunk(name,data): return struct.pack('>I',len(data))+name+data+struct.pack('>I',zlib.crc32(name+data)&0xffffffff)
    raw=b''.join(b'\0'+bytes(pixels[y*32*4:(y+1)*32*4]) for y in range(32))
    return b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',32,32,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(raw,9))+chunk(b'IEND',b'')
def tile(kind,color,variant=0,frame=0):
    out=[]
    for y in range(32):
      for x in range(32):
        rgba=(0,0,0,0)
        inside=2<=x<30 and 2<=y<30
        edge=inside and (x<5 or x>=27 or y<5 or y>=27)
        if kind=='ore':
          if abs(x-15)+abs(y-15)<=12: rgba=(*color,255)
          if abs(x-14)+abs(y-14)<=5: rgba=(255,242,165,255)
        elif kind=='conveyor':
          if inside: rgba=(27+variant*3,32+variant*2,42,255)
          if edge: rgba=(*color,255)
          if 7<=y<=24 and (x+2*frame-y//3)%12<4: rgba=(*color,255)
          if 10<=y<=21 and x==24: rgba=(255,255,255,255)
        elif kind in ('bottom','solid'):
          if inside: rgba=(color[0]//3,color[1]//3,color[2]//3,255)
          if edge: rgba=(*color,255)
          if kind=='solid' and (abs(x-15)<=2 or abs(y-15)<=2): rgba=(240,245,255,255)
        elif kind=='liquid':
          if 5<=x<27 and 5<=y<27: rgba=(255,255,255,255)
        elif kind=='top':
          if edge: rgba=(*color,255)
          if (x+variant*2)%13==0 and (y<7 or y>24): rgba=(255,255,255,255)
        elif kind=='cap':
          if 3<=x<29 and 12<=y<20: rgba=(*color,255)
        out.extend(rgba)
    return out
sprite_manifest={}
def sprite(mod,name,kind,color,variant=0,frame=0):
    pixels=tile(kind,color,variant,frame); data=png(pixels); path=mod/'sprites'/f'{name}.png';write(path,data)
    sprite_manifest[path.relative_to(R).as_posix()]={'png_sha256':hashlib.sha256(data).hexdigest(),'rgba_sha256':hashlib.sha256(bytes(pixels)).hexdigest(),'width':32,'height':32,'opaque_pixels':sum(pixels[i]==255 for i in range(3,len(pixels),4))}
def make_mod(profile,name,defs):
    mod=V/f'{P}-{profile}-data'/'mods'/name
    jwrite(mod/'mod.json',{'name':name,'displayName':f'Port89 {profile} transport fixture','author':'Mindustry Rust port verification','version':'1.0','minGameVersion':'136','description':'Ordinary declarative transport input; no scripts or state injection.','dependencies':[],'java':False,'contentOrder':[d['name'] for d in defs]+['prism-ore']})
    jwrite(mod/'content/items/prism-ore.json',{'name':'Prism ore JSON fallback','description':'Forward-declared requirement fixture item.','color':'d9a64d','hardness':1,'cost':1.25})
    en=[f'item.{name}-prism-ore.name = Prism requirement ore',f'item.{name}-prism-ore.description = Forward-declared ordinary item.']
    zh=[f'item.{name}-prism-ore.name = \u68f1\u6676\u9700\u6c42\u77ff',f'item.{name}-prism-ore.description = Ordinary native transport fixture.']
    sprite(mod,'prism-ore','ore',(217,166,77))
    for index,d in enumerate(defs):
        block={'type':d['type'],'name':d['name']+' JSON fallback','size':1,'health':d['health'],'category':d['category'],'requirements':[f'prism-ore/{index+1}'],'alwaysUnlocked':True,**d['fields']}
        jwrite(mod/'content/blocks'/f"{d['name']}.json",block)
        en += [f"block.{name}-{d['name']}.name = {d['en']}",f"block.{name}-{d['name']}.description = Ordinary {d['type']} fixture; observe canonical fields and real transport."]
        zh += [f"block.{name}-{d['name']}.name = {d['zh']}",f"block.{name}-{d['name']}.description = Ordinary native transport fixture."]
        base=d['name'];c=d['color'];t=d['type']
        if t in ['Conveyor','ArmoredConveyor']:
            for b in range(7):
                for f in range(4): sprite(mod,f'{base}-{b}-{f}','conveyor',c,b,f)
        elif t in ['Conduit','ArmoredConduit']:
            for b in range(5):
                sprite(mod,f'{base}-bottom-{b}','bottom',c,b)
                sprite(mod,f'{base}-top-{b}','top',c,b)
            sprite(mod,f'{base}-cap','cap',c)
        elif t=='LiquidBlock':
            sprite(mod,f'{base}-bottom','bottom',c);sprite(mod,f'{base}-liquid','liquid',c);sprite(mod,f'{base}-top','top',c)
        elif t=='LiquidRouter':
            sprite(mod,f'{base}-bottom','bottom',c);sprite(mod,base,'top',c)
        elif t=='LiquidJunction': sprite(mod,base,'solid',c)
    write(mod/'bundles/bundle.properties','\n'.join(en)+'\n');write(mod/'bundles/bundle_zh_CN.properties','\n'.join(zh)+'\n')
    return mod
items=[
 {'name':'prism-conveyor','type':'Conveyor','health':131,'category':'distribution','fields':{'speed':0.055,'displayedSpeed':7.5,'pushUnits':True},'en':'Prism conveyor','zh':'\u68f1\u6676\u666e\u901a\u8f93\u9001\u5e26','color':(67,204,220)},
 {'name':'prism-armored-conveyor','type':'ArmoredConveyor','health':137,'category':'distribution','fields':{'speed':0.035,'displayedSpeed':4.5,'pushUnits':False},'en':'Prism armored conveyor','zh':'\u68f1\u6676\u88c5\u7532\u8f93\u9001\u5e26','color':(213,111,240)},
]
liquids=[
 {'name':'prism-liquid-block','type':'LiquidBlock','health':139,'category':'liquid','fields':{'liquidCapacity':31.25},'en':'Prism liquid block','zh':'\u68f1\u6676\u57fa\u7840\u6db2\u4f53\u5757','color':(240,194,72)},
 {'name':'prism-conduit','type':'Conduit','health':149,'category':'liquid','fields':{'liquidCapacity':13.5,'liquidPressure':1.25,'timers':5,'botColor':'465766'},'en':'Prism conduit','zh':'\u68f1\u6676\u666e\u901a\u5bfc\u7ba1','color':(58,191,232)},
 {'name':'prism-armored-conduit','type':'ArmoredConduit','health':151,'category':'liquid','fields':{'liquidCapacity':17.25,'liquidPressure':1.1,'timers':6,'botColor':'64516e'},'en':'Prism armored conduit','zh':'\u68f1\u6676\u88c5\u7532\u5bfc\u7ba1','color':(207,123,234)},
 {'name':'prism-liquid-junction','type':'LiquidJunction','health':157,'category':'liquid','fields':{'liquidCapacity':11.5},'en':'Prism liquid junction','zh':'\u68f1\u6676\u6db2\u4f53\u4ea4\u53c9\u5668','color':(104,222,150)},
 {'name':'prism-liquid-router','type':'LiquidRouter','health':163,'category':'liquid','fields':{'liquidCapacity':21.5,'liquidPadding':1.25},'en':'Prism liquid router','zh':'\u68f1\u6676\u6db2\u4f53\u8def\u7531\u5668','color':(246,132,78)},
]
make_mod('item','port89-item-transport',items)
make_mod('liquid','port89-liquid-transport',liquids)
intro=Path('target/verification/native81c-liquid.events').read_text().split('110 trace')[0].strip().splitlines()
def event_writer(profile,defs,frames):
    events=list(intro)
    def add(f,s): events.append(f'{f} {s}')
    def click(f,x,y): add(f,f'move {x} {y}');add(f+1,'left down');add(f+3,'left up')
    def key(f,k): add(f,f'key {k} down');add(f+1,f'key {k} up')
    name=f'port89-{profile}-transport'
    for i,d in enumerate(defs): add(5+i,f"block {name}-{d['name']}")
    add(190,'trace transport-sandbox-player');add(220,'trace transport-sandbox-ready')
    if profile=='item':
        click(230,1237.5,787.5);click(240,937.5,723);add(245,'trace transport-first-conveyor')
        for i,label in enumerate(['mod-armored-conveyor','mod-conveyor','item-void','item-source']):
            key(250+10*i,'left');add(255+10*i,f'trace selected-{label}')
        click(300,771,525);add(370,'trace item-source-built')
        key(380,'right');add(385,'trace selected-item-void');click(390,867,525);add(460,'trace item-void-built')
        key(470,'right');add(475,'trace selected-mod-conveyor');add(476,'move 803 525');add(477,'scroll -1');click(480,803,525);add(550,'trace mod-conveyor-built-east')
        key(560,'right');add(565,'trace selected-mod-armored-conveyor');click(570,835,525);add(640,'trace item-chain-built')
        add(650,'right down');add(651,'right up');click(660,771,525);click(690,681,575);add(710,'trace item-source-copper')
        add(715,'move 867 525')
        for f,label in [(740,'item-flow-pending'),(775,'item-belt-position-a'),(776,'item-belt-position-b'),(900,'item-flow-active'),(1100,'item-flow-measured')]: add(f,f'trace {label}')
        add(1100,f'capture target/verification/{P}-item-flow.png')
        add(1120,f'atlas {name}-prism-conveyor-0-0 target/verification/{P}-item-conveyor-atlas.png')
        add(1121,f'atlas {name}-prism-armored-conveyor-0-0 target/verification/{P}-item-armored-atlas.png')
    else:
        click(230,1312.5,787.5);click(240,937.5,723);add(245,'trace transport-first-liquid-block')
        labels=['mod-liquid-router','mod-liquid-junction','mod-armored-conduit','mod-conduit','mod-liquid-block','liquid-void','liquid-source']
        for i,label in enumerate(labels): key(250+10*i,'left');add(255+10*i,f'trace selected-{label}')
        click(330,771,525);add(400,'trace liquid-source-built')
        key(410,'right');add(415,'trace selected-liquid-void');click(420,771,365);add(490,'trace liquid-void-built')
        key(500,'right');add(505,'trace selected-mod-liquid-block');click(510,803,525);add(580,'trace mod-liquid-block-built-east')
        key(590,'right');add(595,'trace selected-mod-conduit');click(600,771,493);add(670,'trace mod-conduit-built-north')
        key(680,'right');add(685,'trace selected-mod-armored-conduit');click(690,771,461);add(760,'trace mod-armored-conduit-built-north')
        key(770,'right');add(775,'trace selected-mod-liquid-junction');click(780,771,429);add(850,'trace mod-liquid-junction-built')
        key(860,'right');add(865,'trace selected-mod-liquid-router');click(870,771,397);add(940,'trace liquid-chain-built')
        add(950,'right down');add(951,'right up');click(960,771,525);click(990,681,575);add(1010,'trace liquid-source-water')
        add(1015,'move 771 365')
        for f,label in [(1040,'liquid-flow-pending'),(1200,'liquid-flow-active'),(1360,'liquid-flow-measured')]:add(f,f'trace {label}')
        add(1360,f'capture target/verification/{P}-liquid-flow.png')
        click(1400,771,525);click(1430,681,575);add(1450,'trace liquid-source-cleared');add(1460,'move 771 365')
        add(1620,'trace liquid-chain-drained-passive-base-retained');add(1620,f'capture target/verification/{P}-liquid-drained.png')
        for i,(region,short) in enumerate([('prism-liquid-block-top','base'),('prism-conduit-top-0','conduit'),('prism-armored-conduit-top-0','armored'),('prism-liquid-junction','junction'),('prism-liquid-router','router')]):
            add(1630+i,f'atlas {name}-{region} target/verification/{P}-liquid-{short}-atlas.png')
    events.sort(key=lambda line:int(line.split()[0]))
    write(V/f'{P}-{profile}.events','\n'.join(events)+'\n')
    args=['<ROOT_CONFIRMED_IMMUTABLE_EXE>','--assets',str(R/'target/assets'),'--locale','zh_CN','-width','900','-height','700','-maximized','false','--data-dir',str(V/f'{P}-{profile}-data'),'--hidden','--frames',str(frames),'--capture',str(V/f'{P}-{profile}-final.png'),'--input-script',str(V/f'{P}-{profile}.events')]
    jwrite(V/f'{P}-{profile}-args-template.json',args)
event_writer('item',items,1140);event_writer('liquid',liquids,1660)
inputs=[p for profile in ['item','liquid'] for p in sorted((V/f'{P}-{profile}-data').rglob('*')) if p.is_file()]
inputs += [V/f'{P}-{profile}{suffix}' for profile in ['item','liquid'] for suffix in ['.events','-args-template.json']]
manifest={'status':'prepared_not_run','source_basis':['next84-conveyor-mod-result.md','next84-liquid-mod-result.md','next89-mod-observation-result.md','next89-transport-source-routes.md'],'inputs':{p.relative_to(R).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in inputs},'sprites':sprite_manifest,'expected_definitions':{'item':items,'liquid':liquids},'native_geometry':{'physical':[1350,1050],'requested_logical':[900,700],'ui_scale':1.5,'core_tile':[111,84],'core_screen':[675,525],'pixels_per_tile':32},'runs_performed':0}
jwrite(V/f'{P}-fixture-manifest.json',manifest)
print(json.dumps({'prepared_inputs':len(inputs),'png_count':len(sprite_manifest),'runs_performed':0}))
