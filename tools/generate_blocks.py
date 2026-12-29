"""Translate Blocks.java initializers into implemented Rust configuration types.

Untranslated statements remain explicit in docs/blocks-port-open.json. This
generator does not produce block runtimes and does not establish parity.
Source pin: Anuken/Mindustry 19a0f40d44514f4802a8b79770456e7e32e34da0.
Run from the repository root with PYTHONUTF8=1 and the pinned reference checkout.
"""
import collections, hashlib, json, pathlib, re, sys, textwrap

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
fx_runtime=(RUST/'content/fx.rs').read_text()
fx_runtime_sources=[fx_runtime]+[(RUST/'content/fx'/f'{name}.rs').read_text() for name in re.findall(r'\b(\w+)::load\(system\)',fx_runtime)]
implemented_fx=set(re.findall(r'\(\s*\d+,\s*"(\w+)"', '\n'.join(fx_runtime_sources)))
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
 'PointDefenseTurret':('defense/turrets/point_defense_turret.rs','PointDefenseTurret','base.base.block'),
 'TractorBeamTurret':('defense/turrets/tractor_beam_turret.rs','TractorBeamTurret','base.block'),
 'TargetDummy':('defense/target_dummy.rs','DefenseBlock::TargetDummy','block'),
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
power_classes=('PowerNode','Battery','ConsumeGenerator','SolarGenerator','ThermalGenerator','PowerDiode','NuclearReactor','ImpactReactor')
for name in power_classes:logistics[name]='power/'+snake(name)+'.rs'
duct_classes=('Duct','DuctJunction','DuctRouter','OverflowDuct','StackRouter')
for name in duct_classes:logistics[name]='distribution/'+snake(name)+'.rs'
logistics['Unloader']='storage/unloader.rs'
logistics['DirectionalUnloader']='distribution/directional_unloader.rs'
logistics['StackConveyor']='distribution/stack_conveyor.rs'
logistics['MassDriver']='distribution/mass_driver.rs'
bridge_classes=('ItemBridge','BufferedItemBridge','LiquidBridge')
for name in bridge_classes:logistics[name]=('liquid/' if name=='LiquidBridge' else 'distribution/')+snake(name)+'.rs'
direction_bridge_classes=('DuctBridge','DirectionLiquidBridge')
for name in direction_bridge_classes:logistics[name]='distribution/'+snake(name)+'.rs'
environment_typed={'CharacterOverlay':'overlay.floor.block','RuneOverlay':'overlay.floor.block','Cliff':'block','RemoveOre':'overlay.floor.block','RemoveWall':'block','SeaBush':'prop.block','Seaweed':'prop.block','WobbleProp':'prop.block','StaticTree':'wall.prop.block','TallBlock':'block','TreeBlock':'block','ShallowLiquid':'floor.block','ColoredFloor':'floor.block','ColoredWall':'wall.prop.block','SteamVent':'floor.block'}
logic_typed={'LogicBlock':'Processor','MemoryBlock':'Memory','MessageBlock':'Message','LogicDisplay':'Display','CanvasBlock':'Canvas','TileableLogicDisplay':'TileableDisplay','LightBlock':'Light'}
payload_typed={'PayloadBlock':('Block','block'),'PayloadConveyor':('Conveyor','block'),'PayloadRouter':('Router','conveyor.block'),'PayloadVoid':('Void','payload.block'),'Constructor':('Constructor','producer.payload.block'),'PayloadLoader':('Loader','payload.block'),'PayloadUnloader':('Unloader','loader.payload.block')}
payload_extra={'PayloadMassDriver':'MassDriver','PayloadDeconstructor':'Deconstructor','PayloadSource':'Source'}
payload_typed.update({cls:(variant,'payload.block') for cls,variant in payload_extra.items()})
unit_production_classes=('UnitFactory','Reconstructor','UnitAssembler','UnitAssemblerModule')
defense_helper_classes=('Door','AutoDoor','Thruster','ShockMine','Radar','RegenProjector','ShockwaveTower','BaseShield')
cache={v:i for i,v in enumerate(['water','mud','tar','slag','arkycite','cryofluid','space','normal','walls'])}
omissions=[]; translated=0
drawer_outer_assignments=[]
bullet_outer_assignments=[]
turret_outer_fields={}
drawer_sequences={}
effect_locals={}
expression_bindings={}
source_bindings={}
drawer_symbols={}
drawer_turret_assignments=[]
visual_turrets={'fuse','ripple','foreshadow','meltdown','breach','sublimate','titan','afflict','lustre','scathe','smite','malign'}

def replace_symbols(raw, symbols):
    return re.sub(r'"(?:\\.|[^"\\])*"|\b[A-Za-z_]\w*\b',lambda match:match[0] if match[0].startswith('"') else symbols.get(match[0],match[0]),raw)

def local_values(statement):
    match=re.fullmatch(r'(?:int|float|Color|var)\s+(.+)',statement,re.S)
    if not match:return None
    values={}
    for declaration in split(match[1],','):
        pair=re.fullmatch(r'(\w+)\s*=\s*(.*)',declaration,re.S)
        if not pair:raise ValueError(statement)
        values[pair[1]]=replace_symbols(pair[2],values)
    return values

def part_progress(raw):
    compact=re.sub(r'\s+','',raw)
    lambdas={
        'p->Mathf.absin(2f,1f)*p.warmup':'PartProgress::Constant(0.0).absin(2.0, 1.0).mul_progress(PartProgress::Warmup)',
        'p->Mathf.sin(9f,0.2f)*p.warmup':'PartProgress::Constant(0.0).sin(0.0, 9.0, 0.2).mul_progress(PartProgress::Warmup)',
        'p->(Mathf.absin(3f,0.2f)-0.2f)*p.warmup':'PartProgress::Constant(0.0).absin(3.0, 0.2).add(-0.2).mul_progress(PartProgress::Warmup)',
    }
    if compact in lambdas:return lambdas[compact]
    match=re.match(r'PartProgress\.(\w+)',raw)
    if not match:raise ValueError(raw)
    result='PartProgress::'+pascal(match[1]);remaining=raw[match.end():]
    while remaining:
        call=re.match(r'\.(\w+)\(',remaining)
        if not call:raise ValueError(raw)
        start=call.end();depth=1;end=start
        while depth:
            if remaining[end]=='(':depth+=1
            elif remaining[end]==')':depth-=1
            end+=1
        name=call[1];args=split(remaining[start:end-1],',');remaining=remaining[end:]
        if name=='curve' and len(args)==1 and args[0].startswith('Interp.'):
            result+='.curve_interp(crate::arc::math::Interp::'+upper(args[0].split('.')[-1])+')';continue
        if name in ('add','mul') and (args[0].startswith('PartProgress.') or '->' in args[0]):
            result+='.'+name+'_progress('+part_progress(args[0])+')';continue
        types={'inv':[],'slope':[],'clamp':[],'add':['f32'],'mul':['f32'],'min':['PartProgress'],'delay':['f32'],'curve':['f32','f32'],'blend':['PartProgress','f32'],'sustain':['f32','f32','f32'],'shorten':['f32'],'compress':['f32','f32'],'absin':['f32','f32'],'sin':['f32','f32','f32']}
        if name not in types or len(args)!=len(types[name]):raise ValueError(raw)
        result+='.'+snake(name)+'('+', '.join(expression(value,ty) for value,ty in zip(args,types[name]))+')'
    return result

def expression(raw,ty,fields_available=None,field_prefix='config'):
    raw=raw.strip()
    ty=re.sub(r'\b(?:crate::)?(?:arc::graphics::|world::draw::)', '', ty)
    if ty.endswith('::BuildVisibility'): ty='BuildVisibility'
    if ty.endswith('::BuildingCacheLayer'): ty='BuildingCacheLayer'
    if ty.endswith('::UnitSort'):ty='UnitSort'
    if ty.startswith('Option<'):
        if raw=='null': return 'None'
        return 'Some('+expression(raw,ty[7:-1],fields_available,field_prefix)+')'
    if raw in expression_bindings:
        binding_type=expression_bindings[raw]
        if binding_type!=ty:raise ValueError(raw)
        return snake(raw)+('.clone()' if ty in ('String','PartProgress') else '')
    if fields_available and snake(raw) in fields_available and re.fullmatch(r'\w+',raw):
        field=snake(raw)
        if fields_available[field]!=ty:raise ValueError(raw)
        return field_prefix+'.'+field+('.clone()' if ty in ('String','PartProgress') else '')
    if ty=='String':
        if raw in effect_locals:return expression(effect_locals[raw],ty)
        concatenated=split(raw,'+')
        if len(concatenated)>1 and all(re.fullmatch(r'"(?:\\.|[^"\\])*"|-?\d+',part) for part in concatenated):
            return json.dumps(''.join(str(json.loads(part)) for part in concatenated))+'.into()'
        if re.fullmatch(r'"(?:\\.|[^"\\])*"',raw): return raw+'.into()'
        if re.fullmatch(r'(Fx|Sounds)\.\w+',raw):return json.dumps(raw.split('.')[-1])+'.into()'
        if raw.startswith(('new MultiEffect(','new RadialEffect(','new WrapEffect(','new WaveEffect(','new ExplosionEffect(')) or re.match(r'Fx\.\w+\.wrap\(',raw):return json.dumps(compound_effect(raw))+'.into()'
        raise ValueError(raw)
    if ty=='LiquidStack':
        match=re.fullmatch(r'new LiquidStack\((.*)\)',raw,re.S)
        if not match:raise ValueError(raw)
        values=split(match[1],',')
        return 'LiquidStack::new('+expression(values[0],'ContentId')+', '+expression(values[1],'f32')+')'
    if ty=='Vec<Color>' and raw.startswith('new Color[]{'):
        return 'vec!['+', '.join(expression(value,'Color') for value in split(raw[len('new Color[]{'):-1],','))+']'
    if ty=='Vec<ContentId>' and raw.startswith('Seq.with('):
        return 'vec!['+', '.join(expression(value,'ContentId') for value in split(raw[len('Seq.with('):-1],','))+']'
    if ty=='Drawer': return drawer(raw)
    if ty=='PartProgress':return part_progress(raw)
    if ty=='Color':
        if raw.endswith('.cpy()'):return expression(raw[:-6],'Color',fields_available,field_prefix)
        m=re.fullmatch(r'(.+)\.lerp\((.*)\)',raw,re.S)
        if m:
            args=split(m[2],',')
            if len(args)!=2:raise ValueError(raw)
            return '{ let mut color = '+expression(m[1],'Color',fields_available,field_prefix)+'; color.lerp('+expression(args[0],'Color',fields_available,field_prefix)+', '+expression(args[1],'f32',fields_available,field_prefix)+'); color }'
        m=re.fullmatch(r'(.+)\.(a|mul|add)\(([^()]*)\)',raw)
        if m:
            args=split(m[3],',');method=m[2]
            if method=='add' and len(args)==3:method='add_rgba';args.append('0f')
            return '{ let mut color = '+expression(m[1],'Color',fields_available,field_prefix)+'; color.'+method+'('+', '.join(expression(arg,'f32',fields_available,field_prefix) for arg in args)+'); color }'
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
    if (ty=='Interp' or ty.endswith('::Interp')) and re.fullmatch(r'Interp\.\w+',raw):return 'crate::arc::math::Interp::'+upper(raw.split('.')[-1])
    if ty=='fn(f32) -> f32' and re.fullmatch(r'v\s*->\s*Math.max\(Mathf.slope\(v\),\s*0.8f?\)',raw):return '|v| crate::arc::math::Mathf::slope(v).max(0.8)'
    match=re.fullmatch(r'Fx\.(\w+)\.lifetime',raw)
    if match:return expression(fx_lifetimes[match[1]],ty)
    if ty=='BlendMode' and raw.startswith('Blending.'):
        return 'crate::graphics::draw::BlendMode::'+{'additive':'Additive','normal':'Normal','disabled':'Disabled'}[raw.split('.')[1]]
    if ty in ['Category','BuildVisibility','BlockGroup','BuildingCacheLayer']:
        return ty+'::'+pascal(raw.split('.')[-1])
    if ty=='UnitSort' and raw.startswith('UnitSorts.'):
        name=raw[len('UnitSorts.'):]
        return 'crate::entities::unit_sorts::UnitSort::'+('GROUPED' if name=='grouped' else pascal(name))
    if raw.startswith('CacheLayer.'): return str(cache[raw.split('.')[1]])
    if raw.startswith('Team.'): return str({'derelict':0,'sharded':1,'crux':2,'malis':3}[raw.split('.')[1]])
    raw=re.sub(r'\bLayer\.(\w+)',lambda m:'Layer::'+upper(m[1]),raw)
    raw=re.sub(r'\bDrawf\.(\w+)',lambda m:'crate::graphics::drawf::Drawf::'+upper(m[1]),raw)
    raw=raw.replace('this','id').replace('wallHealthMultiplier','4').replace('tilesize','8').replace('Vars.maxBlockSize','16')
    if fields_available:
        for field in fields_available:
            java=re.sub(r'_([a-z])',lambda m:m[1].upper(),field)
            raw=re.sub(r'\b'+java+r'\b',field_prefix+'.'+field,raw)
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
    checked=re.sub(r'(?:config|part|bullet)(?:\.\w+)+','0',raw)
    for variable in expression_bindings:
        raw=re.sub(r'\b'+variable+r'\b',snake(variable),raw)
        checked=re.sub(r'\b'+variable+r'\b','0',checked)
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
        children=re.fullmatch(r'children.add(?:All)?\((.*)\)',statement,re.S)
        if children:
            lines.extend('part.children.push('+draw_part(value)+');' for value in split(children[1],','));continue
        movement=re.fullmatch(r'moves.add\(new PartMove\((.*)\)\)',statement,re.S)
        if movement:
            values=split(movement[1],',')
            lines.append('part.moves.push(PartMove::new('+expression(values[0],'PartProgress')+', '+', '.join(expression(value,'f32') for value in values[1:])+'));')
            continue
        match=re.fullmatch(r'(\w+)\s*=\s*(.*)',statement,re.S)
        if not match:raise ValueError(statement)
        field=snake(match[1]);value=match[2]
        if field in available:lines.append('part.'+field+' = '+expression(value,available[field],available,'part')+';')
        elif field in shared:outer.append('part.'+field+' = '+expression(value,shared[field])+';')
        else:raise ValueError(statement)
    lines.append('let mut part: DrawPart = part.into();');lines+=outer;lines.append('part')
    return '{ '+' '.join(lines)+' }'

def expand_draw_statements(statements,initial_variables=None):
    result=[];variables=dict(initial_variables or {})
    for statement in statements:
        statement=replace_symbols(statement,variables)
        loop=re.match(r'for\(int (\w+)\s*=\s*(\d+);\s*\1\s*([<>])\s*(\d+);\s*\1\s*(\+\+|--)\)\s*\{',statement)
        if loop:
            inner,end=body(statement,loop.end()-1)
            if statement[end:].strip():raise ValueError(statement)
            step=1 if loop[5]=='++' else -1
            if (loop[3],step) not in (('<',1),('>',-1)):raise ValueError(statement)
            for number in range(int(loop[2]),int(loop[4]),step):
                content=re.sub(r'\b'+loop[1]+r'\b',str(number),inner)
                content=re.sub(r'\((\d+)\s*==\s*(\d+)\s*\?\s*("[^"]*")\s*:\s*("[^"]*")\)',lambda m:m[3] if m[1]==m[2] else m[4],content)
                result+=expand_draw_statements(split(content),variables)
        else:
            local=local_values(statement)
            if local:variables.update(local)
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
    for statement in expand_draw_statements(initializers,drawer_symbols):
        ammo_parts=re.fullmatch(r'setAmmoParts\((.*)\)',statement,re.S)
        if ammo_parts:
            args=split(ammo_parts[1],',')
            for index in range(0,len(args),2):
                values=re.fullmatch(r'Seq.with\((.*)\)',args[index+1],re.S)
                if not values:raise ValueError(statement)
                lines.append('draw.ammo_parts.insert(crate::ctype::ContentKey { content_type: crate::ctype::ContentType::Item, id: '+expression(args[index],'ContentId')+' }, vec!['+', '.join(draw_part(value) for value in split(values[1],','))+']);')
            continue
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
                if field in turret_outer_fields:
                    drawer_turret_assignments.append((field,expression(match[2],turret_outer_fields[field])));continue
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
    raw=replace_symbols(raw,source_bindings)
    match=re.fullmatch(r'Fx\.(\w+)',raw)
    if match:
        if match[1] not in implemented_fx:raise ValueError(raw)
        return match[1]
    wrap=re.fullmatch(r'(Fx\.\w+)\.wrap\((.*)\)',raw,re.S)
    if wrap:raw='new WrapEffect('+wrap[1]+', '+wrap[2]+')'
    cls,args,statements=anonymous(raw)
    if cls in ('WaveEffect','ExplosionEffect') and not args:
        available=struct_fields('entities/effect.rs','Effect')|fields('entities/effect/'+snake(cls)+'.rs')
        children=[];parameters=[]
        for statement in statements:
            assignment=re.fullmatch(r'((?:\w+\s*=\s*)+)(.*)',statement,re.S)
            if not assignment:raise ValueError(statement)
            for name in re.findall(r'(\w+)\s*=',assignment[1]):
                field=snake(name)
                value=expression(assignment[2],available[field])
                if re.search(r'\bitems\[',value):raise ValueError(raw)
                parameters.append('effect.'+field+' = '+value+';')
    elif statements:raise ValueError(raw)
    elif cls=='MultiEffect':
        children=[compound_effect(arg) for arg in args];parameters=[]
    elif cls=='RadialEffect' and len(args) in (4,5):
        children=[compound_effect(args[0])]
        parameters=[expression(args[1],'i32'),expression(args[2],'f32'),'0.0',expression(args[3],'f32'),expression(args[4],'f32') if len(args)==5 else '0.0']
    elif cls=='WrapEffect' and len(args) in (2,3):
        children=[compound_effect(args[0])]
        color=expression(args[1],'Color')
        if re.search(r'\bitems\[',color):raise ValueError(raw)
        parameters=[color,expression(args[2],'f32') if len(args)==3 else '0.0']
    else:raise ValueError(raw)
    name='block-effect-'+hashlib.sha256(raw.encode()).hexdigest()[:16]
    compound_effects[name]=(cls,children,parameters)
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
    supported=('BulletType','BasicBulletType','ArtilleryBulletType','MissileBulletType','LaserBoltBulletType','BombBulletType','FireBulletType','LightningBulletType','LaserBulletType','LiquidBulletType','FlakBulletType','EmptyBulletType','ExplosionBulletType','ShrapnelBulletType','RailBulletType','ContinuousBulletType','ContinuousLaserBulletType','ContinuousFlameBulletType','PointLaserBulletType')
    if cls not in supported:raise ValueError(raw)
    path='entities/bullet/'+snake(cls)+'.rs'
    available=struct_fields('entities/bullet/bullet_type.rs','BulletType')
    if cls in ('BasicBulletType','ArtilleryBulletType','MissileBulletType','LaserBoltBulletType','BombBulletType','FlakBulletType'):
        available |= struct_fields('entities/bullet/basic_bullet_type.rs','BasicBulletType')
    if cls in ('ContinuousLaserBulletType','ContinuousFlameBulletType'):
        available |= struct_fields('entities/bullet/continuous_bullet_type.rs','ContinuousBulletType')
    available |= struct_fields(path,cls)
    if cls=='LiquidBulletType':constructor='LiquidBulletType::new(Some(&world.liquids['+expression(args[0],'ContentId')+' as usize]))'
    elif not args:constructor=cls+'::default()'
    elif cls in ('BulletType','LaserBulletType','ContinuousLaserBulletType','ContinuousFlameBulletType') or len(args)==2:
        constructor=cls+'::new('+', '.join(expression(arg,'f32') for arg in args)+')'
    elif len(args)==3:
        constructor=cls+'::with_sprite('+expression(args[0],'f32')+', '+expression(args[1],'f32')+', '+args[2]+')'
    else:raise ValueError(raw)
    variant={'BulletType':'Base','BasicBulletType':'Basic','ArtilleryBulletType':'Artillery','MissileBulletType':'Missile','LaserBoltBulletType':'LaserBolt','BombBulletType':'Bomb','FireBulletType':'Fire','LightningBulletType':'Lightning','LaserBulletType':'Laser','LiquidBulletType':'Liquid','FlakBulletType':'Flak','EmptyBulletType':'Empty','ExplosionBulletType':'Explosion','ShrapnelBulletType':'Shrapnel','RailBulletType':'Rail','ContinuousBulletType':'Continuous','ContinuousLaserBulletType':'ContinuousLaser','ContinuousFlameBulletType':'ContinuousFlame','PointLaserBulletType':'PointLaser'}[cls]
    lines=['let bullet_id = combat.allocate_definition(('+constructor+').into());']
    for statement in statements:
        match=re.fullmatch(r'((?:\w+\s*=\s*)+)(.*)',statement,re.S)
        if not match:raise ValueError(statement)
        value=match[2]
        names = re.findall(r'(\w+)\s*=', match[1])
        if len(names) > 1 and all(name in ('fragBullet', 'intervalBullet', 'lightningType') for name in names):
            # A chained assignment constructs one child and shares its content ID.
            assignments = ' '.join('bullet.' + snake(name) + ' = value;' for name in reversed(names))
            lines.append('{ let value = Some(' + bullet_expression(value) + '); '
                         'let BulletDefinition::' + variant + '(bullet) = '
                         '&mut combat.bullet_types[bullet_id as usize] else { unreachable!() }; '
                         + assignments + ' }')
            continue
        for name in names:
            field=snake(name)
            if field not in available:
                if field not in turret_outer_fields:raise ValueError(statement)
                lines.append('config.'+field+' = '+expression(value,turret_outer_fields[field])+';')
                continue
            if field in ('frag_bullet','interval_bullet','lightning_type'):
                parsed='Some('+bullet_expression(value)+')'
            elif field=='spawn_unit' and value.startswith('new MissileUnitType('):
                unit_cls,unit_args,unit_statements=anonymous(value)
                unit_name=json.loads(unit_args[0])
                if unit_name not in ('scathe-missile','scathe-missile-phase','scathe-missile-surge'):raise ValueError(value)
                method='load_'+unit_name.replace('-','_')
                if unit_name=='scathe-missile-surge':
                    installation='for unit in crate::content::block_missiles::'+method+'(&missile_ids, combat, registry) { units.unit_types.insert(unit.id, std::sync::Arc::new(unit)); }'
                else:
                    installation='let unit = crate::content::block_missiles::'+method+'(&missile_ids, combat, registry); units.unit_types.insert(unit.id, std::sync::Arc::new(unit));'
                parsed='Some({ '+installation+' missile_ids.'+unit_name.replace('-','_')+' })'
            else:
                parsed=expression(value,available[field],available,'bullet')
                if re.search(r'\bbullet\.',parsed):
                    parsed='{ let BulletDefinition::'+variant+'(bullet) = &combat.bullet_types[bullet_id as usize] else { unreachable!() }; '+parsed+' }'
            lines.append('{ let value = '+parsed+'; let BulletDefinition::'+variant+'(bullet) = &mut combat.bullet_types[bullet_id as usize] else { unreachable!() }; bullet.'+field+' = value; }')
    lines.append('bullet_id')
    return '{ '+' '.join(lines)+' }'

def shooting_pattern(raw):
    cls,args,statements=anonymous(raw)
    variant={'ShootPattern':'Single','ShootAlternate':'Alternate','ShootSpread':'Spread','ShootBarrel':'Barrel','ShootHelix':'Helix','ShootSine':'Sine','ShootSummon':'Summon','ShootMulti':'Multi'}[cls]
    available=struct_fields('entities/pattern/'+snake(cls)+'.rs',cls)
    base=struct_fields('entities/pattern/shoot_pattern.rs','ShootPattern')
    if cls=='ShootMulti':constructor='ShootMulti::new('+shooting_pattern(args[0])+', vec!['+', '.join(shooting_pattern(arg) for arg in args[1:])+'])'
    elif not args:constructor=cls+'::default()'
    elif cls=='ShootSpread':constructor=cls+'::new('+expression(args[0],'i32')+', '+expression(args[1],'f32')+')'
    else:constructor=cls+'::new('+', '.join(expression(arg,'f32') for arg in args)+')'
    lines=['let mut shoot = '+constructor+';']
    for statement in statements:
        match=re.fullmatch(r'((?:\w+\s*=\s*)+)(.*)',statement,re.S)
        if not match:raise ValueError(statement)
        for name in re.findall(r'(\w+)\s*=',match[1]):
            field=snake(name);value=match[2]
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
    if cls not in ('ItemTurret','LiquidTurret','PowerTurret','ContinuousTurret','ContinuousLiquidTurret','LaserTurret'):return [],set()
    ammo=next((stmt for stmt in statements if stmt.startswith('ammo(')),None)
    shot=next((stmt for stmt in statements if re.match(r'shootType\s*=',stmt)),None)
    handled=set();lines=[]
    effect_locals.clear();expression_bindings.clear();source_bindings.clear()
    available={}
    for base in ancestry(cls):
        available |= struct_fields('world/blocks/defense/turrets/'+snake(base)+'.rs',base)
    turret_outer_fields.clear();turret_outer_fields.update(available)
    bullet_outer_assignments.clear()
    # Resolve the entire ammunition mapping before emitting a functioning turret.
    # Unsupported projectile subclasses leave the source initializer explicitly open.
    if ammo is None and shot is None:raise ValueError('Turret has no resolved ammunition: '+name)
    limits=[]
    for statement in statements:
        # Keep anonymous projectile construction at its source position, so its
        # captured locals observe earlier turret assignments, not defaults.
        if statement==ammo:
            values=split(ammo[5:-1],',');ammo_lines=[];bullet_outer_assignments.clear()
            for index in range(0,len(values),2):
                ammo_lines.append('('+expression(values[index],'ContentId')+', '+bullet_expression(values[index+1])+')')
            lines.append('config.ammo_types = vec!['+', '.join(ammo_lines)+'];');lines+=bullet_outer_assignments
            handled.add(statement);continue
        if statement==shot:
            bullet_outer_assignments.clear()
            lines.append('config.shoot_type = '+bullet_expression(shot.split('=',1)[1].strip())+';');lines+=bullet_outer_assignments
            handled.add(statement);continue
        local_effect=re.fullmatch(r'Effect (\w+)\s*=\s*(.*)',statement,re.S)
        if local_effect:
            compound_effect(local_effect[2]);effect_locals[local_effect[1]]=local_effect[2]
            handled.add(statement);continue
        local_number=re.fullmatch(r'(float|int) (.*)',statement,re.S)
        if local_number:
            ty='f32' if local_number[1]=='float' else 'i32'
            for declaration in split(local_number[2],','):
                local=re.fullmatch(r'(\w+)\s*=\s*(.*)',declaration,re.S)
                if not local:raise ValueError(statement)
                value=local[2]
                assignment=re.fullmatch(r'(\w+)\s*=\s*(.*)',value,re.S)
                if assignment:
                    key=snake(assignment[1]);field_type=available[key]
                    lines.append('config.'+key+' = '+expression(assignment[2],field_type,available)+';')
                    value=assignment[1]
                lines.append('let '+snake(local[1])+': '+ty+' = '+expression(value,ty,available)+';')
                expression_bindings[local[1]]=ty
                source_bindings[local[1]]=replace_symbols(value,source_bindings)
            handled.add(statement);continue
        local_object=re.fullmatch(r'(Color|var) (.*)',statement,re.S)
        if local_object:
            for declaration in split(local_object[2],','):
                local=re.fullmatch(r'(\w+)\s*=\s*(.*)',declaration,re.S)
                if not local:raise ValueError(statement)
                value=local[2]
                if local_object[1]=='Color' or value.startswith(('Color.','Pal.','new Color(')):ty='Color'
                elif value.startswith('PartProgress.'):ty='PartProgress'
                elif value in expression_bindings:ty=expression_bindings[value]
                else:raise ValueError(statement)
                lines.append('let '+snake(local[1])+': '+ty+' = '+expression(value,ty,available)+';')
                expression_bindings[local[1]]=ty;source_bindings[local[1]]=replace_symbols(value,source_bindings)
            handled.add(statement);continue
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
                elif key=='drawer' and name in visual_turrets:
                    drawer_turret_assignments.clear();drawer_symbols.clear();drawer_symbols.update(source_bindings)
                    drawer(value)
                    lines.extend('config.'+field+' = '+value+';' for field,value in drawer_turret_assignments)
                    parsed='crate::content::turret_drawers::drawer(id).unwrap()'
                else:parsed=expression(value,available[key],available)
                lines.append('config.'+key+' = '+parsed+';')
            else:continue
            handled.add(statement)
        except (ValueError,KeyError):pass
    lines += limits
    if cls=='LaserTurret':lines += ['config.init(&combat.bullet_types, |block| initialize(block, &world.items, &world.liquids));']
    else:lines += ['config.init(&combat.bullet_types);','initialize(&mut config.block, &world.items, &world.liquids);']
    lines += ['world.blocks[id as usize] = config.block.clone();',
              'world.defense.turrets.register(TurretDefinition::'+cls.replace('Turret','')+'(config));']
    return ['        {',f'            let id = Self::{upper(record["variable"])};',
        f'            let mut config = {cls}::new(id, "{name}");',
        '            let constructor_timers = config.block.timers;',
        '            config.block = world.blocks[id as usize].clone();',
        '            config.block.timers = constructor_timers;']+['            '+line for line in lines]+['        }'],handled

def write_turret_drawers():
    out=['// Source: core/src/mindustry/content/Blocks.java',
         '// Source: core/src/mindustry/world/blocks/defense/turrets/Turret.java',
         '// Upstream: 19a0f40d44514f4802a8b79770456e7e32e34da0',
         'use crate::{ContentId, content::{Blocks, Items}, arc::graphics::Color, entities::part::*, graphics::{Pal, Layer}, world::draw::*};',
         '', '/// Source drawer definitions, independent of ammunition/runtime registration.',
         'pub fn drawer(block: ContentId) -> Option<Drawer> {', '    Some(match block {']
    turret_outer_fields.clear();turret_outer_fields.update(struct_fields('world/blocks/defense/turrets/turret.rs','Turret'))
    for record in records:
        if record['name'] not in visual_turrets:continue
        drawer_symbols.clear();raw=None
        for statement in record['init']:
            if statement.startswith('drawer ='):
                raw=statement.split('=',1)[1].strip();break
            local=local_values(replace_symbols(statement,drawer_symbols))
            if local:drawer_symbols.update(local)
        # These four subclasses inherit Turret.java's actual field initializer.
        if raw is None:raw='new DrawTurret()'
        parsed=drawer(raw)
        out+=['        // Blocks.java:'+str(record['line']),
              '        Blocks::'+upper(record['variable'])+' => '+parsed+',']
    out+=['        _ => return None,','    })','}']
    (RUST/'content/turret_drawers.rs').write_text('\n'.join(out)+'\n')
    drawer_symbols.clear();drawer_turret_assignments.clear();turret_outer_fields.clear()

if '--turret-drawers-only' in sys.argv:
    write_turret_drawers()
    raise SystemExit

turret_records={}
for record in records:
    try:lines,handled=turret_initialization(record)
    except (ValueError,KeyError):continue
    if lines:turret_records[record['name']]=(lines,handled)
effect_locals.clear()
expression_bindings.clear()
source_bindings.clear()
turret_outer_fields.clear()

out=['// Source: core/src/mindustry/content/Blocks.java',
     '// Upstream: 19a0f40d44514f4802a8b79770456e7e32e34da0',
     'use std::collections::BTreeMap;',
     'use super::{ContentRegistry, DuplicateContentName, Items, Liquids, StatusEffects, UnitTypes};',
     'use crate::{ContentId, ctype::ContentType,',
     'type_::{Category, Item, Liquid, ItemStack, LiquidStack}, world::{Block, BlockKind,',
     'meta::{Attribute, BlockFlag, BlockGroup, BuildVisibility, env},',
     'consumers::{Consumer, ConsumeItems, ConsumeLiquid, ConsumeLiquids, ConsumePower, ConsumeItemFlammable, ConsumeItemExplosive, ConsumeItemRadioactive, ConsumeLiquidFlammable, ConsumeCoolant},',
     'blocks::{environment::Floor, production::{GenericCrafter, Drill, Pump, Separator, runtime::{ProductionBlock, ProductionRuntime}},',
     'defense::{Wall, ShieldWall, MendProjector, OverdriveProjector, ForceProjector, target_dummy::TargetDummy, runtime::{DefenseBlock, DefenseRuntime}},',
     'distribution::{Conveyor, StackConveyor, Router, Junction, Sorter, OverflowGate, Duct, DuctJunction, DuctRouter, OverflowDuct, StackRouter, DirectionalUnloader, ItemBridge, BufferedItemBridge, DuctBridge, DirectionLiquidBridge, MassDriver, runtime::{LogisticsBlock, LogisticsRuntime}}, liquid::{Conduit, LiquidRouter, LiquidBridge}}}};',
     'use crate::world::blocks::{production::{AttributeCrafter, HeatCrafter, SolidPump, Fracker, Incinerator, ItemIncinerator, BeamDrill, BurstDrill, WallCrafter}, heat::{HeatProducer, HeatConductor}};',
     'use crate::world::blocks::environment::{AirBlock, EmptyFloor, SpawnBlock, OverlayFloor, StaticWall, CharacterOverlay, RuneOverlay, Cliff, RemoveOre, RemoveWall, SeaBush, Seaweed, WobbleProp, StaticTree, TallBlock, TreeBlock, ShallowLiquid, ColoredFloor, ColoredWall, SteamVent, EnvironmentRuntime, EnvironmentBlock};',
     'use crate::{arc::graphics::Color, graphics::pal::Pal};',
     'use crate::{world::draw::*, graphics::layer::Layer};',
     'use crate::graphics::building_cache_layer::BuildingCacheLayer;',
     'use crate::world::blocks::storage::{CoreBlock, StorageBlock, Unloader};',
     'use crate::world::blocks::logic::{LogicBlock, MemoryBlock, MessageBlock, LogicDisplay, CanvasBlock, TileableLogicDisplay, runtime::LogicDefinition};',
     'use crate::world::blocks::power::light_block::LightBlock;',
     'use crate::world::blocks::payloads::{PayloadBlock, PayloadConveyor, PayloadRouter, PayloadVoid, BlockProducer, Constructor, PayloadLoader, PayloadUnloader, PayloadDefinition, PayloadRuntime};',
     'use crate::world::blocks::payloads::{PayloadExtraDefinition, payload_mass_driver::PayloadMassDriver, payload_deconstructor::PayloadDeconstructor, payload_source::PayloadSource};',
     'use crate::world::blocks::power::{PowerNode, Battery, ConsumeGenerator, SolarGenerator, ThermalGenerator, PowerDiode, NuclearReactor, ImpactReactor};',
     'use crate::{entities::{CombatWorld, bullet::*, pattern::*, part::*}, world::blocks::defense::turrets::{ItemTurret, LiquidTurret, PowerTurret, ContinuousTurret, ContinuousLiquidTurret, LaserTurret, PointDefenseTurret, TractorBeamTurret, TurretCoolant, TurretDefinition}};',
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
        if cls in ('PayloadRouter','PayloadVoid','PayloadLoader'):
            base_cls='PayloadConveyor' if cls=='PayloadRouter' else 'PayloadBlock'
            base=fields('world/blocks/payloads/'+snake(base_cls)+'.rs')
            cp={field:'config.'+nested[:-len('block')] for field in base};cf=base|cf
            constructor=f'{cls}::new({base_cls}::new(id, "{r["name"]}"))'
        elif cls=='Constructor':
            base=fields('world/blocks/payloads/payload_block.rs');middle=fields('world/blocks/payloads/block_producer.rs')
            cp={field:'config.producer.payload.' for field in base}|{field:'config.producer.' for field in middle};cf=base|middle|cf
            constructor=f'Constructor::new(BlockProducer::new(PayloadBlock::new(id, "{r["name"]}")))'
        elif cls=='PayloadUnloader':
            base=fields('world/blocks/payloads/payload_block.rs');middle=fields('world/blocks/payloads/payload_loader.rs')
            cp={field:'config.loader.payload.' for field in base}|{field:'config.loader.' for field in middle};cf=base|middle|cf
            constructor=f'PayloadUnloader::new(PayloadBlock::new(id, "{r["name"]}"))'
        elif cls in payload_extra:
            base=fields('world/blocks/payloads/payload_block.rs');cp={field:'config.payload.' for field in base};cf=base|cf
        out.append(f'            let mut config = {constructor};')
        finish=['payloads.definitions.insert(id, PayloadDefinition::Extra(PayloadExtraDefinition::'+variant+'(config)));'] if cls in payload_extra else ['payloads.definitions.insert(id, PayloadDefinition::'+variant+'(config));']
    elif cls in logic_typed:
        cf=fields('world/blocks/'+('power/' if cls=='LightBlock' else 'logic/')+snake(cls)+'.rs');block_path='b'
        if cls=='TileableLogicDisplay':
            base=fields('world/blocks/logic/logic_display.rs');cp={field:'config.display.' for field in base};cf=base|cf
        out += [f'            let mut b = Block::new(id, "{r["name"]}");',f'            let mut config = {cls}::default();','            config.apply(&mut b);']
        finish=['logic_definitions.insert(id, LogicDefinition::'+logic_typed[cls]+'(config));']
    elif cls in environment_typed:
        nested=environment_typed[cls]
        cf=fields('world/blocks/environment/'+snake(cls)+'.rs');block_path='config.'+nested
        out.append(f'            let mut config = {cls}::new(id, "{r["name"]}");')
        finish=[]
        if cls in ('SeaBush','Seaweed','WobbleProp'):
            base=fields('world/blocks/environment/prop.rs');cp={field:'config.prop.' for field in base};cf=base|cf
        if cls in ('StaticTree','ColoredWall'):
            base=fields('world/blocks/environment/prop.rs');middle=fields('world/blocks/environment/static_wall.rs')
            cp={field:'config.wall.prop.' for field in base}|{field:'config.wall.' for field in middle};cf=base|middle|cf
            finish.append('static_walls.insert(id, config.wall.clone());')
        if floor:
            floor_path='config.'+nested[:-len('.block')]
            cp={field:floor_path+'.' for field in ff};cf=ff|cf
            finish.append('floors.insert(id, '+floor_path+'.clone());')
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
        elif cls=='PointDefenseTurret':
            for base in ('BaseTurret','ReloadTurret'):
                cf=fields('world/blocks/defense/turrets/'+snake(base)+'.rs')|cf
        elif cls=='TractorBeamTurret':cf=fields('world/blocks/defense/turrets/base_turret.rs')|cf
        elif cls=='WallCrafter': constructor=f'WallCrafter::new(id, "{r["name"]}", Items::SAND)'
        out.append(f'            let mut config = {constructor};')
        finish=[('production.blocks.insert(id, ' if variant.startswith('Production') else 'defense.register(')+variant+'(config)'+(');' if variant.startswith('Production') else ');')]
        # insert takes the same two final closing parentheses as register.
        finish=[('production.blocks.insert(id, '+variant+'(config));') if variant.startswith('Production') else ('defense.register('+variant+'(config));')]
        if cls=='PointDefenseTurret':finish=['defense.turrets.register_point(config);']
        if cls=='TractorBeamTurret':finish=['defense.turrets.register_tractor(config);']
    else:
        out.append(f'            let mut b = Block::new(id, "{r["name"]}");')
        if log:
            path=logistics[cls]
            if path:
                cf=fields('world/blocks/'+path)
                if cls in ('ConsumeGenerator','SolarGenerator','ThermalGenerator','NuclearReactor','ImpactReactor'):
                    base=fields('world/blocks/power/power_generator.rs');cp={field:'config.generator.' for field in base};cf=base|cf
                if cls in ('BufferedItemBridge','LiquidBridge'):
                    base=fields('world/blocks/distribution/item_bridge.rs');cp={field:'config.bridge.' for field in base};cf=base|cf
                if cls in direction_bridge_classes:
                    base=fields('world/blocks/distribution/direction_bridge.rs');cp={field:'config.bridge.' for field in base};cf=base|cf
                if cls=='StackRouter':
                    base=fields('world/blocks/distribution/duct_router.rs');cp={field:'config.router.' for field in base};cf=base|cf
                logtype={'ArmoredConveyor':'Conveyor','ArmoredConduit':'Conduit'}.get(cls,cls)
                out.append(f'            let mut config = {logtype}::default();')
                if cls in power_classes+duct_classes+bridge_classes+direction_bridge_classes+('Unloader','DirectionalUnloader','StackConveyor','MassDriver'):out.append('            config.apply(&mut b);')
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
            floor_assign=re.fullmatch(r'((?:\w+\.asFloor\(\)\.(?:wall|decoration)\s*=\s*)+)this',stmt)
            multiplier=re.fullmatch(r'(drillMultipliers|itemDurationMultipliers).put\((Items\.\w+),\s*(.*)\)',stmt,re.S)
            color_field=re.fullmatch(r'(\w+)\.(r|g|b|a)\s*=\s*(.*)',stmt,re.S)
            sequence=re.fullmatch(r'var (\w+)\s*=\s*Seq.with\((.*)\)',stmt,re.S)
            palette=re.fullmatch(r'setPaletteFromString\("""(.*)"""\)',stmt,re.S)
            if palette and cls=='CanvasBlock':
                colors=textwrap.dedent(palette[1]).removeprefix('\n').splitlines()
                typed_lines.append('config.palette = vec!['+', '.join(f'0x{int(color,16):06x}ff' for color in colors)+'];')
            elif sequence:
                drawer_sequences[sequence[1]]=[drawer(value) for value in split(sequence[2],',')]
            elif stmt.startswith('for(') and drawer_sequences:
                for addition in expand_draw_statements([stmt]):
                    match=re.fullmatch(r'(\w+).add\((.*)\)',addition,re.S)
                    if not match:raise ValueError(addition)
                    drawer_sequences[match[1]].extend(drawer(value) for value in split(match[2],','))
            elif floor_assign:
                for floor_name,field in re.findall(r'(\w+)\.asFloor\(\)\.(wall|decoration)',floor_assign[1]):
                    value='Some(id)' if field=='decoration' else 'id'
                    special_lines.append('floors.get_mut(&Self::'+upper(floor_name)+').unwrap().'+field+' = '+value+';')
            elif multiplier and snake(multiplier[1]) in cf:
                field=snake(multiplier[1])
                typed_lines.append(cp.get(field,'config.')+field+'.insert('+expression(multiplier[2],'ContentId')+', '+expression(multiplier[3],'f32')+');')
            elif color_field and snake(color_field[1]) in cf:
                field=snake(color_field[1]);typed_lines.append(cp.get(field,'config.')+field+'.'+color_field[2]+' = '+expression(color_field[3],'f32')+';')
            elif m:
                key,op,value=m.groups(); field=snake(key)
                if field=='bot_color' and cls in ('Conduit','ArmoredConduit'):field='bottom_color'
                if field=='arrow_time_scl' and cls in bridge_classes:field='arrow_time_scale'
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
                    elif cls=='PayloadDeconstructor' and field=='item_buffer':v=expression(value,cf[field],bf,block_path)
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
                if cls=='NuclearReactor':stmt=replace_symbols(stmt,{'heating':'config.heating','coolantPower':'config.coolant_power'})
                special_lines+=special(stmt,block_path)
        except (ValueError,KeyError) as e:
            if own: omissions.append({'block':r['name'],'class':cls,'line':line,'statement':stmt})
    out += ['            '+s for s in common_lines]
    out.append(f'            {block_path}.subclass = Some("{cls}".into());')
    out += ['            '+s for s in typed_lines+special_lines]
    if cls=='GenericCrafter': out.append('            config.init(None, None);')
    if cls in ('AttributeCrafter','HeatCrafter','HeatProducer'): out.append('            config.crafter.init(None, None);')
    if cls in ('Drill','Wall','ShieldWall','ForceProjector','PointDefenseTurret'): out.append('            config.init();')
    if cls=='BurstDrill': out.append('            config.drill.init();')
    if cls=='WallCrafter': out.append('            config.init();')
    if cls=='BeamDrill': out.append('            config.block.clip_size = config.block.clip_size.max(config.block.size as f32 * 8.0 + (config.range + 2) as f32 * 8.0 * 2.0);')
    if cls=='AirBlock': out.append('            config.decoration = Some(id);')
    if cls in ('PowerNode','ConsumeGenerator','ThermalGenerator','DuctJunction','NuclearReactor','ImpactReactor'):out.append('            config.init(&mut b);')
    if cls=='Battery':out.append('            config.init();')
    if cls=='ItemBridge':out.append('            config.init(&mut b);')
    if cls in ('BufferedItemBridge','LiquidBridge')+direction_bridge_classes:out.append('            config.bridge.init(&mut b);')
    if cls=='PayloadConveyor':out.append('            config.init();')
    if cls=='PayloadRouter':out.append('            config.conveyor.init();')
    if cls=='PayloadLoader':out.append('            config.init();')
    if cls=='PayloadUnloader':out.append('            config.loader.init();')
    if cls=='LightBlock':out.append('            config.init(&mut b);')
    if cls=='Separator': out.append('            config.consumed_items = config.block.consumers.iter().filter_map(|c| if let Consumer::Items(c) = c { Some(c.items.iter().copied()) } else { None }).flatten().collect();')
    if cls=='TractorBeamTurret':out.append('            config.init(|block| initialize(block, items, liquids));')
    elif r['name'] not in turret_records and cls not in unit_production_classes+defense_helper_classes:out.append(f'            initialize(&mut {block_path}, items, liquids);')
    if cls in ('TallBlock','ColoredWall'):out.append('            config.init();')
    if cls=='PayloadMassDriver':out.append('            config.init();')
    if cls in ('CanvasBlock','TileableLogicDisplay'):out.append('            config.init(&mut b);')
    out.append(f'            all.push({block_path}.clone());')
    out += ['            '+s for s in finish]
    out += ['        }']
    translated+=len(common_lines)+len(typed_lines)+len(special_lines)

# ShallowLiquid.set calls occur after the floor constructors in the source.
for m in re.finditer(r'\(\(ShallowLiquid\)(\w+)\)\.set\(Blocks\.(\w+),\s*Blocks\.(\w+)\)',source):
    target,liquid,floor=m.groups()
    out += ['        {',f'            let liquid = &floors[&Self::{upper(liquid)}];',f'            let floor = &floors[&Self::{upper(floor)}];',
            f'            let EnvironmentBlock::ShallowLiquid(target) = environment.definitions.get_mut(&Self::{upper(target)}).unwrap() else {{ unreachable!() }};',
            '            target.set(liquid, floor);',
            f'            all[Self::{upper(target)} as usize] = target.floor.block.clone();',
            f'            floors.insert(Self::{upper(target)}, target.floor.clone());','        }']
for match in re.finditer(r'Seq.with\(([^)]+)\)\s*\.each\(b -> b.asFloor\(\).wall = (\w+)\)',source):
    for floor in split(match[1],','):
        out.append('        floors.get_mut(&Self::'+upper(floor)+').unwrap().wall = Self::'+upper(match[2])+';')
out += ['        crate::world::blocks::units::content::install(&mut all, &mut payloads, items.len(), |block| initialize(block, items, liquids));',
        '        crate::content::block_defenses::install(&mut all, &mut defense, |block| initialize(block, items, liquids));',
        '        for floor in floors.values_mut() {',
        '            if floor.block.id != Self::AIR { floor.init(|name| registry.id(ContentType::Block, name)); }',
        '        }',
        '        for definition in environment.definitions.values_mut() {',
        '            match definition {',
        '                EnvironmentBlock::CharacterOverlay(value) => value.overlay.floor = floors[&value.overlay.floor.block.id].clone(),',
        '                EnvironmentBlock::RuneOverlay(value) => value.overlay.floor = floors[&value.overlay.floor.block.id].clone(),',
        '                EnvironmentBlock::RemoveOre(value) => value.overlay.floor = floors[&value.overlay.floor.block.id].clone(),',
        '                EnvironmentBlock::ShallowLiquid(value) => value.floor = floors[&value.floor.block.id].clone(),',
        '                EnvironmentBlock::SteamVent(value) => value.floor = floors[&value.floor.block.id].clone(),',
        '                EnvironmentBlock::ColoredFloor(value) => {',
        '                    let id = value.floor.block.id;',
        '                    value.floor = floors[&id].clone(); value.init();',
        '                    all[id as usize] = value.floor.block.clone(); floors.insert(id, value.floor.clone());',
        '                }',
        '                _ => {}',
        '            }',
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
unit_owned={
    'UnitFactory':r'(?:plans(?:\s*=|\.add\()|regionSuffix\s*=)',
    'Reconstructor':r'(?:constructTime\s*=|createSound\s*=|regionSuffix\s*=|showAllCommands\s*=|upgrades\.addAll\()',
    'UnitAssembler':r'(?:plans\.add\(|regionSuffix\s*=|areaSize\s*=)',
    'UnitAssemblerModule':r'regionSuffix\s*=',
}
omissions[:]=[row for row in omissions if not(row['class'] in unit_owned and re.match(unit_owned[row['class']],row['statement']))]
defense_owned={
    'Door':r'(?:openfx|closefx)\s*=',
    'ShockMine':r'(?:damage|tileDamage|length|tendrils)\s*=',
    'RegenProjector':r'(?:range\s*=|baseColor\s*=|healPercent\s*=|Color col\s*=|drawer\s*=)',
    'ShockwaveTower':r'(?:range|reload)\s*=',
    'BaseShield':r'radius\s*=',
}
omissions[:]=[row for row in omissions if not(row['class'] in defense_owned and re.match(defense_owned[row['class']],row['statement']))]
for name,(lines,handled) in turret_records.items():
    turret_out+=lines;turret_supported.append(name)
    omissions[:]=[row for row in omissions if not(row['block']==name and row['statement'] in handled)]
if turret_out:
    out+=['impl Blocks {',
        '    /// Registers concrete turret ammunition in the same combat definition store used by units.',
        '    pub fn load_turrets(world: &mut crate::core::World, combat: &mut CombatWorld, units: &mut crate::entities::UnitWorld, registry: &mut ContentRegistry) -> Result<(), DuplicateContentName> {',
        '        let missile_ids = crate::content::block_missiles::register_names(registry)?;',
        '        crate::world::blocks::distribution::mass_driver_runtime::register(world, combat, Self::MASS_DRIVER);']+turret_out+['        Ok(())','    }','}',
        'fn pattern_base_mut(pattern: &mut Pattern) -> &mut ShootPattern {',
        '    match pattern {',
        '        Pattern::Single(value) => value, Pattern::Alternate(value) => &mut value.base,',
        '        Pattern::Barrel(value) => &mut value.base, Pattern::Helix(value) => &mut value.base,',
        '        Pattern::Multi(value) => &mut value.base, Pattern::Sine(value) => &mut value.base,',
        '        Pattern::Spread(value) => &mut value.base, Pattern::Summon(value) => &mut value.base,',
        '    }','}']
if compound_effects:
    out+=['impl Blocks {',
          '    /// Loads anonymous source effects after the referenced builtin Fx definitions.',
          '    pub fn load_effects(effects: &mut crate::entities::effect::EffectSystem, liquids: &[Liquid]) {']
    for name,(cls,children,parameters) in compound_effects.items():
        out.append('        {')
        for index,child in enumerate(children):out.append('            let child'+str(index)+' = effects.find('+json.dumps(child)+').expect("Builtin and earlier compound effects load first").id;')
        if cls=='MultiEffect':
            out.append('            effects.register_multi('+json.dumps(name)+', vec!['+', '.join('child'+str(index) for index in range(len(children)))+']);')
        elif cls in ('WaveEffect','ExplosionEffect'):
            out.append('            let mut effect = crate::entities::effect::'+cls+'::new();')
            out.extend('            '+statement for statement in parameters)
            out.append('            effect.register(effects, '+json.dumps(name)+');')
        else:
            out.append('            effects.register_'+{'RadialEffect':'radial','WrapEffect':'wrap'}[cls]+'('+json.dumps(name)+', child0, '+', '.join(parameters)+');')
        out.append('        }')
    out+=['        crate::content::block_missiles::load_effects(effects);','    }','}']
(RUST/'content/blocks.rs').write_text('\n'.join(out)+'\n')
(ROOT/'docs/blocks-port-open.json').write_text(json.dumps(omissions,indent=2))
print('blocks',len(records),'translated assignments',translated,'pending initializer statements',len(omissions))
print(collections.Counter(x['class'] for x in omissions))
print('turret runtime registrations',turret_supported)
