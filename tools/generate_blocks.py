"""Translate Blocks.java initializers into implemented Rust configuration types.

Untranslated statements remain explicit in docs/blocks-port-open.json. This
generator does not produce block runtimes and does not establish parity.
Source pin: Anuken/Mindustry 19a0f40d44514f4802a8b79770456e7e32e34da0.
Run from the repository root with PYTHONUTF8=1 and the pinned reference checkout.
"""
import collections, hashlib, json, pathlib, re

ROOT = pathlib.Path(__file__).resolve().parent.parent
JAVA = ROOT/'reference/Mindustry/core/src/mindustry'
RUST = ROOT/'crates/mindustry/src'

def clean(s):
    return re.sub(r'"(?:\\.|[^"\\])*"|/\*[\s\S]*?\*/|//[^\n]*', lambda m: m[0] if m[0].startswith('"') else re.sub(r'[^\n]', ' ', m[0]), s)

def split(s, separator=';'):
    out=[]; start=0; stack=[]; quote=False; escape=False
    for i,c in enumerate(s):
        if quote:
            if escape: escape=False
            elif c=='\\': escape=True
            elif c=='"': quote=False
            continue
        if c=='"': quote=True
        elif c in '({[': stack.append(c)
        elif c in ')}]':
            stack.pop()
            if separator==';' and c=='}' and not stack and re.match(r'\s*for\s*\(',s[start:i+1]):
                out.append(s[start:i+1].strip());start=i+1
        elif c==separator and not stack:
            out.append(s[start:i].strip()); start=i+1
    if s[start:].strip(): out.append(s[start:].strip())
    return out

def body(s, start):
    level=0; quoted=False; escape=False
    for i in range(start,len(s)):
        c=s[i]
        if quoted:
            if escape: escape=False
            elif c=='\\': escape=True
            elif c=='"': quoted=False
        elif c=='"': quoted=True
        elif c=='{': level+=1
        elif c=='}':
            level-=1
            if level==0: return s[start+1:i],i+1
    raise ValueError('Unclosed body')

def snake(s):
    return re.sub(r'([a-z0-9])([A-Z])',r'\1_\2',s).lower()
def upper(s): return snake(s).upper()
def pascal(s): return s[0].upper()+s[1:]

source=clean((JAVA/'content/Blocks.java').read_text())
fx_source=clean((JAVA/'content/Fx.java').read_text())
fx_lifetimes={match[1]:split(match[2],',')[0] for match in re.finditer(r'\b(\w+)\s*=\s*new Effect\(([^)]*?),\s*(?:e|\(e\))\s*->',fx_source)}
implemented_fx=set(re.findall(r'\(\s*\d+,\s*"(\w+)"', (RUST/'content/fx.rs').read_text()))
compound_effects={}
records=[]
for m in re.finditer(r'^        (?:(\w+) = )?new (\w+)\(([^\n]*?)\)(?=\{|;)',source,re.M):
    variable,cls,args=m.groups(); arguments=split(args,',')
    name=arguments[0].strip('"') if arguments[0].startswith('"') else 'ore-'+snake(arguments[0].split('.')[1]).replace('_','-')
    init=''
    if source[m.end():].startswith('{{'): init=body(source,m.end()+1)[0]
    records.append(dict(variable=variable or name.replace('-','_'),name=name,cls=cls,args=arguments,init=split(init),line=source.count('\n',0,m.start())+1))
    if variable=='cliff':
        for i in range(1,17): records.append(dict(variable=f'build{i}',name=f'build{i}',cls='ConstructBlock',args=[str(i)],init=[f'size = {i}'],line=207))
ids={r['variable']:i for i,r in enumerate(records)}
java_classes={p.stem:clean(p.read_text()) for p in (JAVA/'world').rglob('*.java')}

def parent(cls):
    m=re.search(r'public (?:abstract )?class '+cls+r'(?:<[^>]+>)? extends (\w+)',java_classes.get(cls,''))
    return m[1] if m else None
def ancestry(cls):
    p=parent(cls)
    return (ancestry(p) if p and p!='Block' else [])+[cls]

def ctor(cls):
    s=java_classes.get(cls,'')
    matches=list(re.finditer(r'public '+cls+r'\(([^)]*)\)\s*\{',s))
    one=next((m for m in matches if m[1]=='String name'), matches[0] if matches else None)
    return split(body(s,one.end()-1)[0]) if one else []

def fields(path):
    name=''.join(pascal(word) for word in pathlib.Path(path).stem.split('_'))
    return struct_fields(path,name)

def struct_fields(path,name):
    s=(RUST/path).read_text();match=re.search(r'pub struct '+name+r'\s*\{',s)
    if re.search(r'pub struct '+name+r'\s*;',s):return {}
    contents=body(s,match.end()-1)[0]
    return {key:value.strip() for key,value in re.findall(r'pub\s+(\w+)\s*:\s*([^,\n}]+)',contents)}

def anonymous(raw):
    match=re.match(r'new (\w+)\(',raw)
    if not match:raise ValueError(raw)
    start=match.end()-1;depth=0;quote=False
    for end in range(start,len(raw)):
        char=raw[end]
        if char=='"':quote=not quote
        if not quote:
            if char=='(':depth+=1
            elif char==')':
                depth-=1
                if depth==0:break
    tail=raw[end+1:].strip()
    if tail and not (tail.startswith('{{') and tail.endswith('}}')):raise ValueError(raw)
    return match[1],split(raw[start+1:end],','),split(tail[2:-2]) if tail else []
bf=fields('world/block.rs') | fields('ctype/unlockable_content.rs')
ff=fields('world/blocks/environment/floor.rs')
typed={
 'GenericCrafter':('production/generic_crafter.rs','ProductionBlock::Crafter','block'),
 'Drill':('production/drill.rs','ProductionBlock::Drill','block'),
 'Pump':('production/pump.rs','ProductionBlock::Pump','block'),
 'Separator':('production/separator.rs','ProductionBlock::Separator','block'),
 'Wall':('defense/wall.rs','DefenseBlock::Wall','block'),
 'ShieldWall':('defense/shield_wall.rs','DefenseBlock::ShieldWall','wall.block'),
 'MendProjector':('defense/mend_projector.rs','DefenseBlock::Mend','block'),
 'OverdriveProjector':('defense/overdrive_projector.rs','DefenseBlock::Overdrive','block'),
 'ForceProjector':('defense/force_projector.rs','DefenseBlock::Force','block'),
 'AttributeCrafter':('production/attribute_crafter.rs','ProductionBlock::AttributeCrafter','crafter.block'),
 'HeatCrafter':('production/heat_crafter.rs','ProductionBlock::HeatCrafter','crafter.block'),
 'HeatProducer':('heat/heat_producer.rs','ProductionBlock::HeatProducer','crafter.block'),
 'HeatConductor':('heat/heat_conductor.rs','ProductionBlock::HeatConductor','block'),
 'SolidPump':('production/solid_pump.rs','ProductionBlock::SolidPump','pump.block'),
 'Fracker':('production/fracker.rs','ProductionBlock::Fracker','pump.pump.block'),
 'Incinerator':('production/incinerator.rs','ProductionBlock::Incinerator','block'),
 'ItemIncinerator':('production/item_incinerator.rs','ProductionBlock::ItemIncinerator','block'),
 'BeamDrill':('production/beam_drill.rs','ProductionBlock::BeamDrill','block'),
 'BurstDrill':('production/burst_drill.rs','ProductionBlock::BurstDrill','drill.block'),
 'WallCrafter':('production/wall_crafter.rs','ProductionBlock::WallCrafter','block'),
}
logistics={c:('liquid' if c=='Conduit' else 'distribution')+'/'+snake(c)+'.rs' for c in ['Conveyor','Router','Junction','Sorter','OverflowGate','Conduit']}
logistics['ArmoredConveyor']='distribution/conveyor.rs'
logistics['ArmoredConduit']='liquid/conduit.rs'
logistics.update({c:None for c in ['LiquidRouter','LiquidJunction','StorageBlock']})
logistics['LiquidRouter']='liquid/liquid_router.rs'
logistics['CoreBlock']='storage/core_block.rs'
logistics['StorageBlock']='storage/storage_block.rs'
power_classes=('PowerNode','Battery','ConsumeGenerator','SolarGenerator','ThermalGenerator')
for name in power_classes:logistics[name]='power/'+snake(name)+'.rs'
duct_classes=('Duct','DuctJunction','DuctRouter','OverflowDuct')
for name in duct_classes:logistics[name]='distribution/'+snake(name)+'.rs'
logistics['Unloader']='storage/unloader.rs'
logistics['DirectionalUnloader']='distribution/directional_unloader.rs'
environment_typed={'CharacterOverlay':'overlay.floor.block','RuneOverlay':'overlay.floor.block','Cliff':'block','RemoveOre':'overlay.floor.block','RemoveWall':'block'}
logic_typed={'LogicBlock':'Processor','MemoryBlock':'Memory','MessageBlock':'Message','LogicDisplay':'Display'}
payload_typed={'PayloadBlock':('Block','block'),'PayloadConveyor':('Conveyor','block'),'PayloadRouter':('Router','conveyor.block'),'PayloadVoid':('Void','payload.block')}
cache={v:i for i,v in enumerate(['water','mud','tar','slag','arkycite','cryofluid','space','normal','walls'])}
omissions=[]; translated=0
drawer_outer_assignments=[]
bullet_outer_assignments=[]
turret_outer_fields={}
drawer_sequences={}

def expression(raw,ty,fields_available=None):
    raw=raw.strip()
    ty=re.sub(r'\b(?:crate::)?(?:arc::graphics::|world::draw::)', '', ty)
    if ty.endswith('::BuildVisibility'): ty='BuildVisibility'
    if ty.endswith('::BuildingCacheLayer'): ty='BuildingCacheLayer'
    if ty.startswith('Option<'):
        if raw=='null': return 'None'
        return 'Some('+expression(raw,ty[7:-1],fields_available)+')'
    if ty=='String':
        if re.fullmatch(r'"[^"\\]*"(?:\s*\+\s*"[^"\\]*")+',raw):
            return json.dumps(''.join(json.loads(part.strip()) for part in raw.split('+')))+'.into()'
        if raw.startswith('"'): return raw+'.into()'
        if re.fullmatch(r'(Fx|Sounds)\.\w+',raw):return json.dumps(raw.split('.')[-1])+'.into()'
        if raw.startswith('new MultiEffect('):return json.dumps(compound_effect(raw))+'.into()'
        raise ValueError(raw)
    if ty=='LiquidStack':
        match=re.fullmatch(r'new LiquidStack\((.*)\)',raw,re.S)
        if not match:raise ValueError(raw)
        values=split(match[1],',')
        return 'LiquidStack::new('+expression(values[0],'ContentId')+', '+expression(values[1],'f32')+')'
    if ty=='Vec<Color>' and raw.startswith('new Color[]{'):
        return 'vec!['+', '.join(expression(value,'Color') for value in split(raw[len('new Color[]{'):-1],','))+']'
    if ty=='Drawer': return drawer(raw)
    if ty=='PartProgress':
        match=re.fullmatch(r'PartProgress\.(\w+)((?:\.(?:inv|mul|add|delay|curve|min)\([^)]*\))*)',raw)
        if not match:raise ValueError(raw)
        result='PartProgress::'+pascal(match[1])
        for call in re.finditer(r'\.(\w+)\(([^)]*)\)',match[2]):
            result+='.'+snake(call[1])+'('+', '.join(expression(arg,'PartProgress' if call[1]=='min' else 'f32') for arg in split(call[2],','))+')'
        return result
    if ty=='Color':
        m=re.fullmatch(r'(.+?)(?:\.cpy\(\))?\.(a|mul)\(([^)]+)\)',raw)
        if m: return '{ let mut color = '+expression(m[1],'Color')+'; color.'+m[2]+'('+expression(m[3],'f32')+'); color }'
        m=re.fullmatch(r'new Color\((.*)\)',raw)
        if m:return 'Color::new('+', '.join(expression(value,'f32') for value in split(m[1],','))+')'
        m=re.fullmatch(r'(Items|Liquids)\.(\w+)\.color',raw)
        if m:return m[1].lower()+'['+m[1]+'::'+upper(m[2])+' as usize].color'
        m=re.fullmatch(r'Team\.(\w+)\.color',raw)
        if m:return 'crate::game::Team::get('+expression('Team.'+m[1],'TeamId')+').color'
        m=re.fullmatch(r'Color.valueOf\("([0-9a-fA-F]+)"\)',raw)
        if m: return 'Color::rgba8888(0x'+m[1]+('ff' if len(m[1])==6 else '')+')'
        if re.fullmatch(r'Pal\.\w+',raw): return 'Pal::'+upper(raw[4:])
        if re.fullmatch(r'Color\.\w+',raw): return 'Color::'+upper(raw[6:])
        raise ValueError(raw)
    if ty=='DrawInterp':
        m=re.fullmatch(r'Interp.pow(\d+)(In|Out)',raw)
        if m:return 'DrawInterp::Pow'+m[2]+'('+m[1]+'.0)'
        if raw in ('Interp.linear','Interp.slope','Interp.one','Interp.zero'):return 'DrawInterp::'+pascal(raw.split('.')[1])
        raise ValueError(raw)
    match=re.fullmatch(r'Fx\.(\w+)\.lifetime',raw)
    if match:return expression(fx_lifetimes[match[1]],ty)
    if ty=='BlendMode' and raw.startswith('Blending.'):
        return 'crate::graphics::draw::BlendMode::'+{'additive':'Additive','normal':'Normal','disabled':'Disabled'}[raw.split('.')[1]]
    if ty in ['Category','BuildVisibility','BlockGroup','BuildingCacheLayer']:
        return ty+'::'+pascal(raw.split('.')[-1])
    if raw.startswith('CacheLayer.'): return str(cache[raw.split('.')[1]])
    if raw.startswith('Team.'): return str({'derelict':0,'sharded':1,'crux':2,'malis':3}[raw.split('.')[1]])
    raw=re.sub(r'\bLayer\.(\w+)',lambda m:'Layer::'+upper(m[1]),raw)
    raw=re.sub(r'\bDrawf\.(\w+)',lambda m:'crate::graphics::drawf::Drawf::'+upper(m[1]),raw)
    raw=raw.replace('this','id').replace('wallHealthMultiplier','4').replace('tilesize','8').replace('Vars.maxBlockSize','16')
    if fields_available:
        for field in fields_available:
            java=re.sub(r'_([a-z])',lambda m:m[1].upper(),field)
            raw=re.sub(r'\b'+java+r'\b','config.'+field,raw)
    raw=raw.replace('Mathf.PI','3.1415927').replace('Mathf.sqrt2','1.4142135623730951')
    raw=re.sub(r'\b(Items|Liquids|StatusEffects|UnitTypes)\.(\w+)',lambda m:m[1]+'::'+upper(m[2]),raw)
    raw=re.sub(r'\bEnv\.(\w+)',lambda m:'env::'+upper(m[1]),raw)
    raw=re.sub(r'\bAttribute\.(\w+)',lambda m:'Attribute::'+upper(m[1]),raw)
    raw=re.sub(r'\bBlocks\.(\w+)',lambda m:'Self::'+upper(m[1]),raw)
    if raw in ids: return 'Self::'+upper(raw)
    if raw in ('true','false','id'): return raw
    if re.fullmatch(r'(Items|Liquids|StatusEffects|UnitTypes|Self|env|Attribute)::\w+',raw): return raw
    if raw in ('Integer.MAX_VALUE','Integer.MIN_VALUE'): return 'i32::'+('MAX' if raw.endswith('MAX_VALUE') else 'MIN')
    if raw in ('Float.MAX_VALUE','Float.MIN_VALUE'):return 'f32::MAX' if raw.endswith('MAX_VALUE') else 'f32::from_bits(1)'
    raw=re.sub(r'(\d+(?:\.\d+)?)f\b',r'\1',raw)
    checked=re.sub(r'config\.\w+','0',raw)
    checked=re.sub(r'(?:env|Layer|crate::graphics::drawf::Drawf)::[A-Z_]+','0',checked)
    if not re.fullmatch(r'[\d\s.+*/()|~\-]+',checked):
        raise ValueError(raw)
    raw=raw.replace('~','!')
    if ty in ('f32','f64'): raw=re.sub(r'(?<![\w.])\d+(?:\.\d+)?',lambda m:m[0] if '.' in m[0] else m[0]+'.0',raw)
    return raw

def draw_part(raw):
    cls,args,statements=anonymous(raw)
    available=struct_fields('entities/part/'+snake(cls)+'.rs',cls)
    shared=struct_fields('entities/part/draw_part.rs','DrawPart')
    if cls=='RegionPart' and args:
        value=expression(args[0],'String')
        constructor=cls+'::new('+value.removesuffix('.into()')+')'
    elif not args:constructor=cls+'::default()'
    else:raise ValueError(raw)
    lines=['let mut part = '+constructor+';'];outer=[]
    for statement in statements:
        movement=re.fullmatch(r'moves.add\(new PartMove\((.*)\)\)',statement,re.S)
        if movement:
            values=split(movement[1],',')
            lines.append('part.moves.push(PartMove::new('+expression(values[0],'PartProgress')+', '+', '.join(expression(value,'f32') for value in values[1:])+'));')
            continue
        match=re.fullmatch(r'(\w+)\s*=\s*(.*)',statement,re.S)
        if not match:raise ValueError(statement)
        field=snake(match[1]);value=match[2]
        if field in available:lines.append('part.'+field+' = '+expression(value,available[field])+';')
        elif field in shared:outer.append('part.'+field+' = '+expression(value,shared[field])+';')
        else:raise ValueError(statement)
    lines.append('let mut part: DrawPart = part.into();');lines+=outer;lines.append('part')
    return '{ '+' '.join(lines)+' }'

def expand_draw_statements(statements):
    result=[];variables={}
    for statement in statements:
        loop=re.match(r'for\(int (\w+)\s*=\s*(\d+);\s*\1\s*<\s*(\d+);\s*\1\s*\+\+\)\s*\{',statement)
        if loop:
            inner,end=body(statement,loop.end()-1)
            if statement[end:].strip():raise ValueError(statement)
            for number in range(int(loop[2]),int(loop[3])):
                content=re.sub(r'\b'+loop[1]+r'\b',str(number),inner)
                content=re.sub(r'\((\d+)\s*==\s*(\d+)\s*\?\s*("[^"]*")\s*:\s*("[^"]*")\)',lambda m:m[3] if m[1]==m[2] else m[4],content)
                result+=expand_draw_statements(split(content))
        else:
            for key,value in variables.items():statement=re.sub(r'\b'+key+r'\b',value,statement)
            local=re.fullmatch(r'(?:int|float) (\w+)\s*=\s*(.*)',statement,re.S)
            if local:variables[local[1]]=local[2]
            else:result.append(statement)
    return result

def drawer(raw):
    match=re.match(r'new (Draw\w+)\(',raw)
    if not match: raise ValueError(raw)
    cls=match[1]; start=match.end()-1; depth=0;quoted=False
    for end in range(start,len(raw)):
        char=raw[end]
        if char=='"':quoted=not quoted
        if not quoted:
            if char=='(':depth+=1
            elif char==')':
                depth-=1
                if depth==0:break
    arguments=split(raw[start+1:end],',');tail=raw[end+1:].strip();initializers=[]
    if tail:
        if not tail.startswith('{{') or not tail.endswith('}}'): raise ValueError(raw)
        initializers=split(tail[2:-2])
    exports=(RUST/'world/draw/mod.rs').read_text()
    if not re.search(r'pub use \w+::'+cls+r';',exports):raise ValueError(raw)
    icon=None
    if cls=='DrawMulti':
        additions=re.fullmatch(r'(\w+).add\((.*)\)',arguments[0],re.S) if len(arguments)==1 else None
        if additions:
            sequence=drawer_sequences[additions[1]]+[drawer(value) for value in split(additions[2],',')]
            result='Drawer::multi(vec!['+', '.join(sequence)+'])'
        else:result='Drawer::multi(vec!['+', '.join(drawer(value) for value in arguments)+'])'
        for statement in initializers:
            m=re.fullmatch(r'iconOverride\s*=\s*new String\[\]\{(.*)\}',statement,re.S)
            if not m:raise ValueError(statement)
            icon='Some(vec!['+', '.join(expression(value,'String') for value in split(m[1],','))+'])'
        return result if icon is None else '{ let mut draw = '+result+'; draw.icon_override = '+icon+'; draw }'
    config_fields=fields('world/draw/'+snake(cls)+'.rs')
    lines=[]
    if cls=='DrawRegion':
        constructor='DrawRegion::new('+arguments[0]+')' if arguments else 'DrawRegion::default()'
        if len(arguments)>1:lines.append('draw.rotate_speed = '+expression(arguments[1],'f32')+';')
        if len(arguments)>2:lines.append('draw.spin_sprite = '+expression(arguments[2],'bool')+';')
    elif cls=='DrawBlurSpin':
        constructor='DrawBlurSpin::new('+arguments[0]+', '+expression(arguments[1],'f32')+')'
    elif cls in ('DrawLiquidTile','DrawLiquidRegion'):
        constructor=cls+'::new('+expression(arguments[0],'ContentId')+')' if arguments else cls+'::default()'
        if cls=='DrawLiquidTile' and len(arguments)>1:lines.append('draw.padding = '+expression(arguments[1],'f32')+';')
        elif len(arguments)>1:raise ValueError(raw)
    elif cls in ('DrawHeatInput','DrawPower'):
        constructor=cls+'::new('+arguments[0]+')' if arguments else cls+'::default()'
    elif cls=='DrawHeatRegion':
        constructor=cls+'::default()'
        if arguments:lines.append('draw.suffix = '+expression(arguments[0],'String')+';')
    elif cls=='DrawGlowRegion':
        constructor=cls+'::default()'
        if arguments:
            value=arguments[0]
            field='suffix' if value.startswith('"') else 'rotate' if value in ('true','false') else 'layer'
            lines.append('draw.'+field+' = '+expression(value,config_fields[field])+';')
    elif cls=='DrawHeatOutput':
        constructor=cls+'::default()'
        if arguments:lines.append('draw.rot_offset = '+expression(arguments[0],'i32')+';')
        if len(arguments)>1:lines.append('draw.draw_glow = '+expression(arguments[1],'bool')+';')
    elif cls=='DrawFlame':
        constructor=cls+'::new('+expression(arguments[0],'Color')+')' if arguments else cls+'::default()'
    elif cls=='DrawBubbles':
        constructor=cls+'::default()'
        if arguments:lines.append('draw.color = '+expression(arguments[0],'Color')+';')
    elif cls=='DrawPulseShape':
        constructor=cls+'::default()'
        if arguments:lines.append('draw.square = '+expression(arguments[0],'bool')+';')
    elif cls=='DrawTurret':constructor=cls+'::new('+arguments[0]+')' if arguments else cls+'::default()'
    elif not arguments:constructor=cls+'::default()'
    else:raise ValueError(raw)
    for statement in expand_draw_statements(initializers):
        parts=re.fullmatch(r'parts.add(?:All)?\((.*)\)',statement,re.S)
        if parts:
            lines.extend('draw.parts.push('+draw_part(part)+');' for part in split(parts[1],','))
            continue
        component=re.fullmatch(r'(\w+)\.(r|g|b|a)\s*=\s*(.*)',statement,re.S)
        if component and snake(component[1]) in config_fields:
            lines.append('draw.'+snake(component[1])+'.'+component[2]+' = '+expression(component[3],'f32')+';')
            continue
        match=re.fullmatch(r'(\w+)\s*=\s*(.*)',statement,re.S)
        if not match:raise ValueError(statement)
        field=snake(match[1])
        if field=='icon_override':
            match=re.fullmatch(r'new String\[\]\{(.*)\}',match[2],re.S)
            if not match:raise ValueError(statement)
            icon='Some(vec!['+', '.join(expression(value,'String') for value in split(match[1],','))+'])'
        else:
            if field not in config_fields:
                if field not in bf:raise ValueError(statement)
                drawer_outer_assignments.append((field,expression(match[2],bf[field])))
            else:lines.append('draw.'+field+' = '+expression(match[2],config_fields[field])+';')
    result=constructor+'.into()' if not lines else '{ let mut draw = '+constructor+'; '+' '.join(lines)+' draw.into() }'
    return result if icon is None else '{ let mut draw: Drawer = '+result+'; draw.icon_override = '+icon+'; draw }'

def item_stacks(raw):
    if raw in ('ItemStack.empty','with()'): return 'vec![]'
    m=re.fullmatch(r'ItemStack.mult\((\w+).requirements,\s*([^)]*)\)',raw)
    if m: return 'ItemStack::mult(&all[Self::'+upper(m[1])+' as usize].requirements, '+expression(m[2],'f32')+')'
    if raw.startswith(('with(','ItemStack.with(')):
        a=split(raw[raw.index('(')+1:-1],',')
        return 'vec!['+', '.join('ItemStack::new('+expression(a[i],'ContentId')+', '+expression(a[i+1],'i32')+')' for i in range(0,len(a),2))+']'
    matches=re.findall(r'new ItemStack\((Items\.\w+),\s*([^)]*)\)',raw)
    if matches: return 'vec!['+', '.join('ItemStack::new('+expression(i,'ContentId')+', '+expression(n,'i32')+')' for i,n in matches)+']'
    raise ValueError(raw)

def compound_effect(raw):
    cls,args,statements=anonymous(raw)
    if cls!='MultiEffect' or statements:raise ValueError(raw)
    children=[]
    for arg in args:
        match=re.fullmatch(r'Fx\.(\w+)',arg)
        if match:
            if match[1] not in implemented_fx:raise ValueError(arg)
            children.append(match[1])
        else:children.append(compound_effect(arg))
    name='block-effect-'+hashlib.sha256(raw.encode()).hexdigest()[:16]
    compound_effects[name]=children
    return name

def special(stmt,target):
    dynamic=re.fullmatch(r'consume\(new (Consume(?:ItemFlammable|ItemExplosive|ItemRadioactive|LiquidFlammable|Coolant))\((.*)\)\)',stmt,re.S)
    if dynamic:
        cls=dynamic[1];args=split(dynamic[2],',');variant=cls[len('Consume'):]
        config=cls+'::default()' if not args else cls+'::new('+', '.join(expression(value,'f32') for value in args)+')'
        return [target+'.add_consumer(Consumer::'+variant+'('+config+'));']
    m=re.fullmatch(r'researchCostMultipliers.put\((Items\.\w+),\s*(.*)\)',stmt,re.S)
    if m: return [target+'.research_cost_multipliers.insert('+expression(m[1],'ContentId')+', '+expression(m[2],'f32')+');']
    m=re.fullmatch(r'attributes.set\(Attribute\.(\w+),\s*(.*)\)',stmt,re.S)
    if m: return [target+'.attributes.set(Attribute::'+upper(m[1])+', '+expression(m[2],'f32')+');']
    if stmt.startswith('requirements('):
        args=split(stmt[len('requirements('):-1],',')
        vis=args[1] if args[1].startswith('BuildVisibility.') else 'BuildVisibility.shown'
        req=args[2] if args[1].startswith('BuildVisibility.') else args[1]
        return [target+'.category = '+expression(args[0],'Category')+';',target+'.build_visibility = '+expression(vis,'BuildVisibility')+';',target+'.requirements = '+item_stacks(req)+';']
    m=re.match(r'consume(Power|PowerBuffered|Item|Items|Liquid|Liquids)\((.*)',stmt,re.S)
    if m:
        # Match the first argument list, followed by fluent Consume configuration.
        start=stmt.index('('); depth=0; end=None
        for i in range(start,len(stmt)):
            if stmt[i]=='(': depth+=1
            if stmt[i]==')':
                depth-=1
                if depth==0: end=i;break
        a=split(stmt[start+1:end],','); kind=m[1]; suffix=stmt[end+1:]
        if kind=='Power': expr='ConsumePower::new('+expression(a[0],'f32')+', 0.0, false)'; variant='Power'
        elif kind=='PowerBuffered': expr='ConsumePower::new(0.0, '+expression(a[0],'f32')+', true)'; variant='Power'
        elif kind=='Item': expr='ConsumeItems::new(vec![ItemStack::new('+expression(a[0],'ContentId')+', '+(expression(a[1],'i32') if len(a)>1 else '1')+')])';variant='Items'
        elif kind=='Items': expr='ConsumeItems::new('+item_stacks(a[0])+')';variant='Items'
        elif kind=='Liquid': expr='ConsumeLiquid::new('+expression(a[0],'ContentId')+', '+expression(a[1],'f32')+')';variant='Liquid'
        elif kind=='Liquids':
            raw=a[0]
            if not raw.startswith('LiquidStack.with('): raise ValueError(stmt)
            values=split(raw[len('LiquidStack.with('):-1],',')
            expr='ConsumeLiquids::new(vec!['+', '.join('LiquidStack::new('+expression(values[i],'ContentId')+', '+expression(values[i+1],'f32')+')' for i in range(0,len(values),2))+'])';variant='Liquids'
        else: raise ValueError(stmt)
        if suffix:
            if not re.fullmatch(r'(?:\.boost\(\)|\.optional\((?:true|false),\s*(?:true|false)\)|\.update\((?:true|false)\))+',suffix): raise ValueError(stmt)
            return ['{ let mut c = '+expr+'; c.base = c.base'+suffix+'; '+target+'.add_consumer(Consumer::'+variant+'(c)); }']
        return [target+'.add_consumer(Consumer::'+variant+'('+expr+'));']
    raise ValueError(stmt)

def bullet_expression(raw):
    cls,args,statements=anonymous(raw)
    supported=('BulletType','BasicBulletType','ArtilleryBulletType','MissileBulletType','LaserBoltBulletType','BombBulletType','FireBulletType','LightningBulletType','LaserBulletType','LiquidBulletType','FlakBulletType')
    if cls not in supported:raise ValueError(raw)
    path='entities/bullet/'+snake(cls)+'.rs'
    available=struct_fields('entities/bullet/bullet_type.rs','BulletType')
    if cls not in ('BulletType','FireBulletType','LightningBulletType','LaserBulletType','LiquidBulletType'):
        available |= struct_fields('entities/bullet/basic_bullet_type.rs','BasicBulletType')
    available |= struct_fields(path,cls)
    if cls=='LiquidBulletType':constructor='LiquidBulletType::new(Some(&world.liquids['+expression(args[0],'ContentId')+' as usize]))'
    elif not args:constructor=cls+'::default()'
    elif cls=='BulletType' or cls=='LaserBulletType' or len(args)==2:
        constructor=cls+'::new('+', '.join(expression(arg,'f32') for arg in args)+')'
    elif len(args)==3:
        constructor=cls+'::with_sprite('+expression(args[0],'f32')+', '+expression(args[1],'f32')+', '+args[2]+')'
    else:raise ValueError(raw)
    lines=['let mut bullet = '+constructor+';']
    for statement in statements:
        match=re.fullmatch(r'((?:\w+\s*=\s*)+)(.*)',statement,re.S)
        if not match:raise ValueError(statement)
        value=match[2]
        for name in re.findall(r'(\w+)\s*=',match[1]):
            field=snake(name)
            if field not in available:
                if field not in turret_outer_fields:raise ValueError(statement)
                bullet_outer_assignments.append('config.'+field+' = '+expression(value,turret_outer_fields[field])+';')
                continue
            if field in ('frag_bullet','interval_bullet','lightning_type'):
                parsed='Some('+bullet_expression(value)+')'
            else:parsed=expression(value,available[field])
            lines.append('bullet.'+field+' = '+parsed+';')
    lines.append('combat.register_definition(bullet.into())')
    return '{ '+' '.join(lines)+' }'

def shooting_pattern(raw):
    cls,args,statements=anonymous(raw)
    variant={'ShootPattern':'Single','ShootAlternate':'Alternate','ShootSpread':'Spread','ShootBarrel':'Barrel','ShootHelix':'Helix','ShootSine':'Sine','ShootSummon':'Summon'}[cls]
    available=struct_fields('entities/pattern/'+snake(cls)+'.rs',cls)
    base=struct_fields('entities/pattern/shoot_pattern.rs','ShootPattern')
    if not args:constructor=cls+'::default()'
    elif cls=='ShootSpread':constructor=cls+'::new('+expression(args[0],'i32')+', '+expression(args[1],'f32')+')'
    else:constructor=cls+'::new('+', '.join(expression(arg,'f32') for arg in args)+')'
    lines=['let mut shoot = '+constructor+';']
    for statement in statements:
        match=re.fullmatch(r'(\w+)\s*=\s*(.*)',statement,re.S)
        if not match:raise ValueError(statement)
        field=snake(match[1]);value=match[2]
        if field in base:
            prefix='shoot.' if cls=='ShootPattern' else 'shoot.base.';ty=base[field]
        elif field in available:prefix='shoot.';ty=available[field]
        else:raise ValueError(statement)
        if ty=='Vec<f32>' and value.startswith('new float[]{'):
            parsed='vec!['+', '.join(expression(x,'f32') for x in split(value[len('new float[]{'):-1],','))+']'
        else:parsed=expression(value,ty)
        lines.append(prefix+field+' = '+parsed+';')
    lines.append('Pattern::'+variant+'(shoot)')
    return '{ '+' '.join(lines)+' }'

def turret_initialization(record):
    cls=record['cls'];name=record['name'];statements=record['init']
    if cls not in ('ItemTurret','LiquidTurret','PowerTurret'):return [],set()
    ammo=next((stmt for stmt in statements if stmt.startswith('ammo(')),None)
    shot=next((stmt for stmt in statements if re.match(r'shootType\s*=',stmt)),None)
    handled=set();lines=[]
    available={}
    for base in ('BaseTurret','ReloadTurret','Turret',cls):
        available |= struct_fields('world/blocks/defense/turrets/'+snake(base)+'.rs',base)
    turret_outer_fields.clear();turret_outer_fields.update(available)
    bullet_outer_assignments.clear()
    # Resolve the entire ammunition mapping before emitting a functioning turret.
    # Unsupported projectile subclasses leave the source initializer explicitly open.
    if ammo:
        values=split(ammo[5:-1],',');ammo_lines=[]
        for index in range(0,len(values),2):
            ammo_lines.append('('+expression(values[index],'ContentId')+', '+bullet_expression(values[index+1])+')')
        lines.append('config.ammo_types = vec!['+', '.join(ammo_lines)+'];');handled.add(ammo)
    elif shot:
        lines.append('config.shoot_type = '+bullet_expression(shot.split('=',1)[1].strip())+';');handled.add(shot)
    else:raise ValueError('Turret has no resolved ammunition: '+name)
    lines += bullet_outer_assignments
    limits=[]
    for statement in statements:
        if statement in handled:continue
        try:
            match=re.fullmatch(r'(\w+)\s*=\s*(.*)',statement,re.S)
            coolant=re.fullmatch(r'(?:coolant\s*=\s*)?consumeCoolant\((.*)\)',statement,re.S)
            liquid_coolant=re.fullmatch(r'coolant\s*=\s*consume\(new ConsumeLiquid\((.*)\)\)',statement,re.S)
            nested=re.fullmatch(r'shoot\.(\w+)\s*=\s*(.*)',statement,re.S)
            limit=re.fullmatch(r'limitRange\((.*)\)',statement,re.S)
            if coolant:
                values=split(coolant[1],',');amount=expression(values[0],'f32')
                constructor='ConsumeCoolant::new('+amount+')' if len(values)==1 else 'ConsumeCoolant::with_phase('+amount+', '+', '.join(expression(value,'bool') for value in values[1:])+')'
                lines.append('{ let mut coolant = '+constructor+'; coolant.base.optional = true; coolant.base.booster = true; coolant.base.update = false; config.coolant = Some(TurretCoolant::Coolant(coolant.clone())); config.block.add_consumer(Consumer::Coolant(coolant)); }')
            elif liquid_coolant:
                values=split(liquid_coolant[1],',')
                lines.append('{ let mut coolant = ConsumeLiquid::new('+expression(values[0],'ContentId')+', '+expression(values[1],'f32')+'); coolant.base.optional = true; coolant.base.booster = true; coolant.base.update = false; config.coolant = Some(TurretCoolant::Liquid(coolant.clone())); config.block.add_consumer(Consumer::Liquid(coolant)); }')
            elif nested:
                key=snake(nested[1]);ty=struct_fields('entities/pattern/shoot_pattern.rs','ShootPattern')[key]
                lines.append('pattern_base_mut(&mut config.shoot).'+key+' = '+expression(nested[2],ty)+';')
            elif limit:
                limits.append('config.limit_range(&mut combat.bullet_types, '+(expression(limit[1],'f32') if limit[1].strip() else '9.0')+');')
            elif match:
                key=snake(match[1]);value=match[2]
                if key in bf:continue # Already loaded into the shared canonical Block.
                if key not in available:raise ValueError(statement)
                if key=='shoot':parsed=shooting_pattern(value)
                else:parsed=expression(value,available[key],available)
                lines.append('config.'+key+' = '+parsed+';')
            else:continue
            handled.add(statement)
        except (ValueError,KeyError):pass
    lines += limits
    lines += ['for bullet in &mut combat.bullet_types[bullet_start..] { bullet.initialize(); }']
    lines += ['config.init(&combat.bullet_types);','initialize(&mut config.block, &world.items, &world.liquids);',
              'world.blocks[id as usize] = config.block.clone();',
              'world.defense.turrets.register(TurretDefinition::'+cls.replace('Turret','')+'(config));']
    return ['        {',f'            let id = Self::{upper(record["variable"])};',
        f'            let mut config = {cls}::new(id, "{name}");',
        '            let constructor_timers = config.block.timers;',
        '            config.block = world.blocks[id as usize].clone();',
        '            config.block.timers = constructor_timers;',
        '            let bullet_start = combat.bullet_types.len();']+['            '+line for line in lines]+['        }'],handled

turret_records={}
for record in records:
    try:lines,handled=turret_initialization(record)
    except (ValueError,KeyError):continue
    if lines:turret_records[record['name']]=(lines,handled)

out=['// Source: core/src/mindustry/content/Blocks.java',
     '// Upstream: 19a0f40d44514f4802a8b79770456e7e32e34da0',
     'use std::collections::BTreeMap;',
     'use super::{ContentRegistry, DuplicateContentName, Items, Liquids, StatusEffects, UnitTypes};',
     'use crate::{ContentId, ctype::ContentType,',
     'type_::{Category, Item, Liquid, ItemStack, LiquidStack}, world::{Block, BlockKind,',
     'meta::{Attribute, BlockFlag, BlockGroup, BuildVisibility, env},',
     'consumers::{Consumer, ConsumeItems, ConsumeLiquid, ConsumeLiquids, ConsumePower, ConsumeItemFlammable, ConsumeItemExplosive, ConsumeItemRadioactive, ConsumeLiquidFlammable, ConsumeCoolant},',
     'blocks::{environment::Floor, production::{GenericCrafter, Drill, Pump, Separator, runtime::{ProductionBlock, ProductionRuntime}},',
     'defense::{Wall, ShieldWall, MendProjector, OverdriveProjector, ForceProjector, runtime::{DefenseBlock, DefenseRuntime}},',
     'distribution::{Conveyor, Router, Junction, Sorter, OverflowGate, Duct, DuctJunction, DuctRouter, OverflowDuct, DirectionalUnloader, runtime::{LogisticsBlock, LogisticsRuntime}}, liquid::{Conduit, LiquidRouter}}}};',
     'use crate::world::blocks::{production::{AttributeCrafter, HeatCrafter, SolidPump, Fracker, Incinerator, ItemIncinerator, BeamDrill, BurstDrill, WallCrafter}, heat::{HeatProducer, HeatConductor}};',
     'use crate::world::blocks::environment::{AirBlock, EmptyFloor, SpawnBlock, OverlayFloor, StaticWall, CharacterOverlay, RuneOverlay, Cliff, RemoveOre, RemoveWall, EnvironmentRuntime, EnvironmentBlock};',
     'use crate::{arc::graphics::Color, graphics::pal::Pal};',
     'use crate::{world::draw::*, graphics::layer::Layer};',
     'use crate::graphics::building_cache_layer::BuildingCacheLayer;',
     'use crate::world::blocks::storage::{CoreBlock, StorageBlock, Unloader};',
     'use crate::world::blocks::logic::{LogicBlock, MemoryBlock, MessageBlock, LogicDisplay, runtime::LogicDefinition};',
     'use crate::world::blocks::payloads::{PayloadBlock, PayloadConveyor, PayloadRouter, PayloadVoid, PayloadDefinition, PayloadRuntime};',
     'use crate::world::blocks::power::{PowerNode, Battery, ConsumeGenerator, SolarGenerator, ThermalGenerator};',
     'use crate::{entities::{CombatWorld, bullet::*, pattern::*, part::*}, world::blocks::defense::turrets::{ItemTurret, LiquidTurret, PowerTurret, TurretCoolant, TurretDefinition}};',
     '', 'pub struct Blocks {', '    pub all: Vec<Block>,', '    pub floors: BTreeMap<ContentId, Floor>,',
     '    pub static_walls: BTreeMap<ContentId, StaticWall>,',
     '    pub environment: EnvironmentRuntime,',
     '    pub logic_definitions: BTreeMap<ContentId, LogicDefinition>,',
     '    pub payloads: PayloadRuntime,',
     '    pub logistics: LogisticsRuntime,', '    pub production: ProductionRuntime,', '    pub defense: DefenseRuntime,', '}',
     'impl Blocks {',f'    pub const COUNT: usize = {len(records)};']
for i,r in enumerate(records): out.append('    pub const '+upper(r['variable'])+f': ContentId = {i};')
out += ['    pub fn load(registry: &mut ContentRegistry, items: &[Item], liquids: &[Liquid]) -> Result<Self, DuplicateContentName> {',
        '        let mut all = Vec::with_capacity(Self::COUNT);',
        '        let mut floors: BTreeMap<ContentId, Floor> = BTreeMap::new();',
        '        let mut static_walls: BTreeMap<ContentId, StaticWall> = BTreeMap::new();',
        '        let mut environment = EnvironmentRuntime::default();',
        '        let mut logic_definitions = BTreeMap::new();',
        '        let mut payloads = PayloadRuntime::default();',
        '        let mut logistics = LogisticsRuntime::default();',
        '        let mut production = ProductionRuntime::default();',
        '        let mut defense = DefenseRuntime::default();']

for r in records:
    drawer_sequences.clear()
    cls=r['cls']; line=r['line']; floor='Floor' in ancestry(cls); config=cls in typed or cls in payload_typed; log=cls in logistics
    out+=['',f'        // Blocks.java:{line} — {cls}', '        {',f'            let id = registry.register(ContentType::Block, "{r["name"]}")?;']
    cf={}; cp={}; block_path='b'; finish=[]
    if cls in payload_typed:
        variant,nested=payload_typed[cls]
        cf=fields('world/blocks/payloads/'+snake(cls)+'.rs');block_path='config.'+nested
        constructor=f'{cls}::new(id, "{r["name"]}")'
        if cls in ('PayloadRouter','PayloadVoid'):
            base_cls='PayloadConveyor' if cls=='PayloadRouter' else 'PayloadBlock'
            base=fields('world/blocks/payloads/'+snake(base_cls)+'.rs')
            cp={field:'config.'+nested[:-len('block')] for field in base};cf=base|cf
            constructor=f'{cls}::new({base_cls}::new(id, "{r["name"]}"))'
        out.append(f'            let mut config = {constructor};')
        finish=['payloads.definitions.insert(id, PayloadDefinition::'+variant+'(config));']
    elif cls in logic_typed:
        cf=fields('world/blocks/logic/'+snake(cls)+'.rs');block_path='b'
        out += [f'            let mut b = Block::new(id, "{r["name"]}");',f'            let mut config = {cls}::default();','            config.apply(&mut b);']
        finish=['logic_definitions.insert(id, LogicDefinition::'+logic_typed[cls]+'(config));']
    elif cls in environment_typed:
        nested=environment_typed[cls]
        cf=fields('world/blocks/environment/'+snake(cls)+'.rs');block_path='config.'+nested
        out.append(f'            let mut config = {cls}::new(id, "{r["name"]}");')
        finish=[]
        if floor:
            cp={field:'config.overlay.floor.' for field in ff};cf=ff|cf
            finish.append('floors.insert(id, config.overlay.floor.clone());')
        finish.append('environment.definitions.insert(id, EnvironmentBlock::'+cls+'(config));')
    elif floor:
        variants=r['args'][1] if cls=='Floor' and len(r['args'])>1 else '3'
        constructor=f'Floor::with_variants(id, "{r["name"]}", {variants})'
        if cls in ('AirBlock','EmptyFloor','OverlayFloor'): constructor=f'{cls}::new(id, "{r["name"]}").floor'
        if cls=='SpawnBlock': constructor=f'SpawnBlock::new(id, "{r["name"]}").overlay.floor'
        out.append(f'            let mut config = {constructor};')
        cf=ff; block_path='config.block'
        if 'OverlayFloor' in ancestry(cls): out.append('            config.block.kind = BlockKind::OverlayFloor;')
        if cls=='OreBlock':
            item=r['args'][-1]; out+=['            config.block.kind = BlockKind::OreBlock;', '            config.block.item_drop = Some('+expression(item,'ContentId')+');']
        finish=['floors.insert(id, config);']
    elif cls=='StaticWall':
        cf=fields('world/blocks/environment/prop.rs')|fields('world/blocks/environment/static_wall.rs')
        cp={'layer':'config.prop.'};block_path='config.prop.block'
        out.append(f'            let mut config = StaticWall::new(id, "{r["name"]}");')
        finish=['static_walls.insert(id, config);']
    elif config:
        path,variant,nested=typed[cls];cf=fields('world/blocks/'+path);block_path='config.'+nested
        constructor=f'{cls}::new(id, "{r["name"]}")'
        if nested=='crafter.block':
            base=fields('world/blocks/production/generic_crafter.rs');cp={f:'config.crafter.' for f in base};cf=base|cf
            constructor=f'{cls}::new(GenericCrafter::new(id, "{r["name"]}"))'
        elif cls=='SolidPump':
            base=fields('world/blocks/production/pump.rs');cp={f:'config.pump.' for f in base};cf=base|cf
            constructor=f'SolidPump::new(id, "{r["name"]}", Liquids::WATER)'
        elif cls=='Fracker':
            base=fields('world/blocks/production/pump.rs');middle=fields('world/blocks/production/solid_pump.rs')
            cp={f:'config.pump.pump.' for f in base}|{f:'config.pump.' for f in middle};cf=base|middle|cf
            constructor=f'Fracker::new(SolidPump::new(id, "{r["name"]}", Liquids::WATER))'
        elif cls=='BurstDrill':
            base=fields('world/blocks/production/drill.rs');cp={f:'config.drill.' for f in base};cf=base|cf
            constructor=f'BurstDrill::new(Drill::new(id, "{r["name"]}"))'
        elif cls=='ShieldWall':
            base=fields('world/blocks/defense/wall.rs');cp={f:'config.wall.' for f in base};cf=base|cf
        elif cls=='WallCrafter': constructor=f'WallCrafter::new(id, "{r["name"]}", Items::SAND)'
        out.append(f'            let mut config = {constructor};')
        finish=[('production.blocks.insert(id, ' if variant.startswith('Production') else 'defense.register(')+variant+'(config)'+(');' if variant.startswith('Production') else ');')]
        # insert takes the same two final closing parentheses as register.
        finish=[('production.blocks.insert(id, '+variant+'(config));') if variant.startswith('Production') else ('defense.register('+variant+'(config));')]
    else:
        out.append(f'            let mut b = Block::new(id, "{r["name"]}");')
        if log:
            path=logistics[cls]
            if path:
                cf=fields('world/blocks/'+path)
                if cls in ('ConsumeGenerator','SolarGenerator','ThermalGenerator'):
                    base=fields('world/blocks/power/power_generator.rs');cp={field:'config.generator.' for field in base};cf=base|cf
                logtype={'ArmoredConveyor':'Conveyor','ArmoredConduit':'Conduit'}.get(cls,cls)
                out.append(f'            let mut config = {logtype}::default();')
                if cls in power_classes+duct_classes+('Unloader','DirectionalUnloader'):out.append('            config.apply(&mut b);')
            else: cf={}
            variant={'StorageBlock':'Storage','CoreBlock':'Core'}.get(cls,cls)
            finish=['logistics.definitions.insert(id, LogisticsBlock::'+variant+(' (config)' if path else '')+');']
    typed_lines=[]; common_lines=[]; special_lines=[]
    # Apply Java ancestor constructor metadata even for subclasses without a dispatcher yet.
    inherited=[]
    for ancestor in ancestry(cls):
        if ancestor not in ('Block',): inherited += ctor(ancestor)
    statements=[]
    for stmt in inherited+r['init']:
        chained=re.fullmatch(r'((?:\w+\s*=\s*){2,})([\s\S]+)',stmt)
        if chained:
            statements.extend([(name+' = '+chained[2],stmt in r['init']) for name in re.findall(r'(\w+)\s*=',chained[1])])
        else: statements.append((stmt,stmt in r['init']))
    for stmt,own in statements:
        drawer_outer_assignments.clear()
        m=re.fullmatch(r'(?:this\.)?(\w+)\s*(=|\|=|\+=|\*=|\^=)\s*([\s\S]+)',stmt)
        try:
            wall_assign=re.fullmatch(r'((?:\w+\.asFloor\(\)\.wall\s*=\s*)+)this',stmt)
            multiplier=re.fullmatch(r'(drillMultipliers|itemDurationMultipliers).put\((Items\.\w+),\s*(.*)\)',stmt,re.S)
            color_field=re.fullmatch(r'(\w+)\.(r|g|b|a)\s*=\s*(.*)',stmt,re.S)
            sequence=re.fullmatch(r'var (\w+)\s*=\s*Seq.with\((.*)\)',stmt,re.S)
            if sequence:
                drawer_sequences[sequence[1]]=[drawer(value) for value in split(sequence[2],',')]
            elif stmt.startswith('for(') and drawer_sequences:
                for addition in expand_draw_statements([stmt]):
                    match=re.fullmatch(r'(\w+).add\((.*)\)',addition,re.S)
                    if not match:raise ValueError(addition)
                    drawer_sequences[match[1]].extend(drawer(value) for value in split(match[2],','))
            elif wall_assign:
                for floor_name in re.findall(r'(\w+)\.asFloor',wall_assign[1]):
                    special_lines.append('floors.get_mut(&Self::'+upper(floor_name)+').unwrap().wall = id;')
            elif multiplier and snake(multiplier[1]) in cf:
                field=snake(multiplier[1])
                typed_lines.append(cp.get(field,'config.')+field+'.insert('+expression(multiplier[2],'ContentId')+', '+expression(multiplier[3],'f32')+');')
            elif color_field and snake(color_field[1]) in cf:
                field=snake(color_field[1]);typed_lines.append(cp.get(field,'config.')+field+'.'+color_field[2]+' = '+expression(color_field[3],'f32')+';')
            elif m:
                key,op,value=m.groups(); field=snake(key)
                if field=='bot_color' and cls in ('Conduit','ArmoredConduit'):field='bottom_color'
                if own and field=='item_consumer' and cls in ('ForceProjector','WallCrafter'):
                    item=re.search(r'Items\.(\w+)',value)[1]
                    typed_lines += ['{ let mut c = ConsumeItems::new(vec![ItemStack::new(Items::'+upper(item)+', 1)]);',
                        'c.base = c.base.boost(); config.item_consumer = Some(Consumer::Items(c.clone())); config.block.add_consumer(Consumer::Items(c)); }']
                elif own and field=='item_consumer' and value.startswith('consumeItem('):
                    special_lines += special(value,block_path)
                elif field in bf and field not in ('content','id','name','stats'):
                    if field=='research_cost': v='Some('+item_stacks(value)+')'
                    elif field=='flags' and value.startswith('EnumSet.of('):
                        v='vec!['+', '.join('BlockFlag::'+pascal(x.split('.')[-1]) for x in split(value[11:-1],','))+']'
                    else: v=expression(value,bf[field])
                    common_lines.append(f'{block_path}.{field} {op} {v};')
                elif field in cf and field not in ('block','wall'):
                    if not own and config: continue
                    if field=='results': v=item_stacks(value)
                    elif field=='output_liquids' and value.startswith('LiquidStack.with('):
                        values=split(value[len('LiquidStack.with('):-1],',')
                        v='Some(vec!['+', '.join('LiquidStack::new('+expression(values[i],'ContentId')+', '+expression(values[i+1],'f32')+')' for i in range(0,len(values),2))+'])'
                    elif field=='liquid_output_directions' and value.startswith('new int[]{'): v='vec!['+value[len('new int[]{'):-1]+']'
                    else: v=expression(value,cf[field])
                    typed_lines.append(f'{cp.get(field,"config.")}{field} {op} {v};')
                    common_lines.extend(f'{block_path}.{outer} = {value};' for outer,value in drawer_outer_assignments)
                elif field=='blocked_item' and 'blocked_items' in cf:
                    typed_lines.append(cp.get('blocked_items','config.')+'blocked_items = vec!['+expression(value,'ContentId')+'];')
                elif own and config and key in ('outputItem','outputLiquid','outputItems','outputLiquids','results'):
                    if key in ('outputItem','outputItems','results'):
                        v=item_stacks(value); dest='results' if key=='results' else 'output_items';v=v if key=='results' else 'Some('+v+')'
                    else:
                        liquid=re.findall(r'new LiquidStack\((Liquids\.\w+),\s*([^)]*)\)',value)
                        if not liquid: raise ValueError(stmt)
                        v='Some(vec!['+', '.join('LiquidStack::new('+expression(i,'ContentId')+', '+expression(n,'f32')+')' for i,n in liquid)+'])';dest='output_liquids'
                    typed_lines.append(f'{cp.get(dest,"config.")}{dest} = {v};')
                elif own: raise ValueError(stmt)
            elif own:
                special_lines+=special(stmt,block_path)
        except (ValueError,KeyError) as e:
            if own: omissions.append({'block':r['name'],'class':cls,'line':line,'statement':stmt})
    out += ['            '+s for s in common_lines]
    out.append(f'            {block_path}.subclass = Some("{cls}".into());')
    out += ['            '+s for s in typed_lines+special_lines]
    if cls=='GenericCrafter': out.append('            config.init(None, None);')
    if cls in ('AttributeCrafter','HeatCrafter','HeatProducer'): out.append('            config.crafter.init(None, None);')
    if cls in ('Drill','Wall','ShieldWall','ForceProjector'): out.append('            config.init();')
    if cls=='BurstDrill': out.append('            config.drill.init();')
    if cls=='WallCrafter': out.append('            config.init();')
    if cls=='BeamDrill': out.append('            config.block.clip_size = config.block.clip_size.max(config.block.size as f32 * 8.0 + (config.range + 2) as f32 * 8.0 * 2.0);')
    if cls=='AirBlock': out.append('            config.decoration = Some(id);')
    if cls in ('PowerNode','ConsumeGenerator','ThermalGenerator','DuctJunction'):out.append('            config.init(&mut b);')
    if cls=='Battery':out.append('            config.init();')
    if cls=='PayloadConveyor':out.append('            config.init();')
    if cls=='PayloadRouter':out.append('            config.conveyor.init();')
    if cls=='Separator': out.append('            config.consumed_items = config.block.consumers.iter().filter_map(|c| if let Consumer::Items(c) = c { Some(c.items.iter().copied()) } else { None }).flatten().collect();')
    if r['name'] not in turret_records:out.append(f'            initialize(&mut {block_path}, items, liquids);')
    out.append(f'            all.push({block_path}.clone());')
    out += ['            '+s for s in finish]
    out += ['        }']
    translated+=len(common_lines)+len(typed_lines)+len(special_lines)

# ShallowLiquid.set calls occur after the floor constructors in the source.
for m in re.finditer(r'\(\(ShallowLiquid\)(\w+)\)\.set\(Blocks\.(\w+),\s*Blocks\.(\w+)\)',source):
    target,liquid,floor=m.groups()
    out += ['        {',f'            let liquid = floors[&Self::{upper(liquid)}].clone();',f'            let variants = all[Self::{upper(floor)} as usize].variants;',f'            let target = floors.get_mut(&Self::{upper(target)}).unwrap();',
            '            target.is_liquid = true; target.block.variants = variants; target.status = liquid.status;',
            '            target.liquid_drop = liquid.liquid_drop; target.block.cache_layer = liquid.block.cache_layer; target.shallow = true;',
            f'            all[Self::{upper(target)} as usize] = target.block.clone();','        }']
for match in re.finditer(r'Seq.with\(([^)]+)\)\s*\.each\(b -> b.asFloor\(\).wall = (\w+)\)',source):
    for floor in split(match[1],','):
        out.append('        floors.get_mut(&Self::'+upper(floor)+').unwrap().wall = Self::'+upper(match[2])+';')
out += ['        for floor in floors.values_mut() {',
        '            if floor.block.id != Self::AIR { floor.init(|name| registry.id(ContentType::Block, name)); }',
        '        }', '        Ok(Self { all, floors, static_walls, environment, logic_definitions, payloads, logistics, production, defense })', '    }',
        '    pub fn get(&self, id: ContentId) -> &Block { &self.all[id as usize] }',
        '    pub fn into_world(self, items: Vec<crate::type_::Item>, liquids: Vec<crate::type_::Liquid>) -> crate::core::World {',
        '        let mut world = crate::core::World::new(self.all, items.len(), liquids.len());',
        '        world.items = items; world.liquids = liquids; world.floors = self.floors;',
        '        world.static_walls = self.static_walls;',
        '        world.environment = self.environment;',
        '        world.processors.definitions = self.logic_definitions;',
        '        world.payloads = self.payloads;',
        '        world.logistics = self.logistics; world.production = self.production; world.defense = self.defense;',
        '        world', '    }','}',
        'fn initialize(block: &mut Block, items: &[Item], liquids: &[Liquid]) {',
        '    block.requirements.sort_by_key(|stack| stack.item);',
        '    block.init_consumers(items, liquids);',
        '    block.init_geometry(|item| items[item as usize].health_scaling);',
        '    if !block.requirements.is_empty() && block.build_time < 0.0 {',
        '        block.build_time = block.requirements.iter().map(|stack| stack.amount as f32 * items[stack.item as usize].cost).sum();',
        '    }',
        '    if block.build_time < 0.0 { block.build_time = 20.0; }',
        '    block.build_time *= block.build_cost_multiplier;',
        '}']
turret_out=[];turret_supported=[]
for name,(lines,handled) in turret_records.items():
    turret_out+=lines;turret_supported.append(name)
    omissions[:]=[row for row in omissions if not(row['block']==name and row['statement'] in handled)]
if turret_out:
    out+=['impl Blocks {',
        '    /// Registers concrete turret ammunition in the same combat definition store used by units.',
        '    pub fn load_turrets(world: &mut crate::core::World, combat: &mut CombatWorld) {']+turret_out+['    }','}',
        'fn pattern_base_mut(pattern: &mut Pattern) -> &mut ShootPattern {',
        '    match pattern {',
        '        Pattern::Single(value) => value, Pattern::Alternate(value) => &mut value.base,',
        '        Pattern::Barrel(value) => &mut value.base, Pattern::Helix(value) => &mut value.base,',
        '        Pattern::Multi(value) => &mut value.base, Pattern::Sine(value) => &mut value.base,',
        '        Pattern::Spread(value) => &mut value.base, Pattern::Summon(value) => &mut value.base,',
        '    }','}']
if compound_effects:
    out+=['impl Blocks {',
          '    /// Loads anonymous source MultiEffects after the referenced builtin Fx definitions.',
          '    pub fn load_effects(effects: &mut crate::entities::effect::EffectSystem) {']
    for name,children in compound_effects.items():
        out.append('        {')
        for index,child in enumerate(children):out.append('            let child'+str(index)+' = effects.find('+json.dumps(child)+').expect("Builtin and earlier compound effects load first").id;')
        out.append('            effects.register_multi('+json.dumps(name)+', vec!['+', '.join('child'+str(index) for index in range(len(children)))+']);')
        out.append('        }')
    out+=['    }','}']
(RUST/'content/blocks.rs').write_text('\n'.join(out)+'\n')
(ROOT/'docs/blocks-port-open.json').write_text(json.dumps(omissions,indent=2))
print('blocks',len(records),'translated assignments',translated,'pending initializer statements',len(omissions))
print(collections.Counter(x['class'] for x in omissions))
print('turret runtime registrations',turret_supported)
