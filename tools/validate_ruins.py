"""Independent bounded NBT decoder and compatibility checks for ruined structures."""
from collections import Counter
from io import BytesIO
from pathlib import Path
import gzip
import json
import struct

ROOT=Path(__file__).resolve().parents[1]/'data'/'zombie_apocalypse'


def exact(f,n):
    assert 0<=n<=8_000_000
    b=f.read(n)
    assert len(b)==n, 'truncated NBT'
    return b


def num(f,fmt):
    return struct.unpack(fmt,exact(f,struct.calcsize(fmt)))[0]


def string(f):
    return exact(f,num(f,'>H')).decode()


def val(f,t,depth=0):
    assert depth<24
    if t==3: return num(f,'>i')
    if t==8: return string(f)
    if t==9:
        child,count=num(f,'>B'),num(f,'>i')
        assert 0<=count<=30_000
        return [val(f,child,depth+1) for _ in range(count)]
    if t==10:
        out={}
        while (child:=num(f,'>B'))!=0:
            key=string(f)
            assert key not in out
            out[key]=val(f,child,depth+1)
        return out
    raise AssertionError(f'unsupported tag {t}')


def resource(id,folder,suffix='.json'):
    namespace,name=id.split(':',1)
    assert namespace=='zombie_apocalypse' and '..' not in name
    p=ROOT/folder/(name+suffix)
    assert p.is_file(),p
    return p


def load(path):
    return json.loads(path.read_text(encoding='utf-8'))


def inspect_template(path):
    with gzip.open(path,'rb') as g:
        raw=g.read(8_000_001)
    assert len(raw)<=8_000_000
    f=BytesIO(raw)
    assert num(f,'>B')==10 and string(f)==''
    nbt=val(f,10)
    assert f.read()==b'' and nbt['DataVersion']==5023 and nbt['entities']==[]
    sz=nbt['size']
    assert len(sz)==3 and all(0<x<=32 for x in sz)
    palette=nbt['palette']
    assert palette and all(x['Name'].startswith('minecraft:') for x in palette)
    assert len({json.dumps(x,sort_keys=True) for x in palette})==len(palette)
    positions={}
    caches=[]
    for b in nbt['blocks']:
        pos=tuple(b['pos'])
        assert len(pos)==3 and all(0<=v<m for v,m in zip(pos,sz)) and pos not in positions
        assert 0<=b['state']<len(palette)
        state=palette[b['state']]
        positions[pos]=state['Name']
        if state['Name']=='minecraft:chest':
            assert 'nbt' in b, (path,pos)
            assert b['nbt']['id']=='minecraft:chest' and 'Items' not in b['nbt']
            table=resource(b['nbt']['LootTable'],'loot_table')
            assert state['Properties']['type']=='single'
            caches.append((pos,state['Properties']['facing'],table))
        else:
            assert 'nbt' not in b
    assert len(positions)<=6500 and 4<=len(caches)<=11
    for (x,y,z),facing,_ in caches:
        dx,dz={'north':(0,-1),'south':(0,1),'east':(1,0),'west':(-1,0)}[facing]
        assert positions.get((x,y+1,z))=='minecraft:air',('blocked chest lid',path,x,y,z)
        for yy in (y,y+1):
            assert positions.get((x+dx,yy,z+dz))=='minecraft:air',('blocked chest approach',path,x,y,z)
        assert positions.get((x+dx,y-1,z+dz)) not in (None,'minecraft:air'),('missing approach floor',path,x,y,z)
    print(path.stem,sz,len(positions),'blocks',len(caches),'accessible loot containers')
    return Counter(table for _,_,table in caches)


def validate_loot(table):
    data=load(table)
    assert data['type']=='minecraft:chest' and 1<=len(data['pools'])<=2
    for pool in data['pools']:
        rolls=pool['rolls']
        if isinstance(rolls,dict):
            assert rolls['type']=='minecraft:uniform' and 1<=rolls['min']<=rolls['max']<=4
        else:
            assert rolls==1
        assert any(e['type']=='minecraft:empty' for e in pool['entries'])
        for e in pool['entries']:
            assert e['weight']>0
            if e['type']=='minecraft:item':
                id=e['name']
                if id.startswith('zombie_apocalypse:'):
                    # Existing blocks may have an implicit block item.
                    if id.endswith(':medicine_table'):
                        resource(id,'horizon/block')
                    else:
                        resource(id,'horizon/item')
                else:
                    assert id.startswith('minecraft:')
                for function in e.get('functions',[]):
                    c=function['count']
                    assert function['function']=='minecraft:set_count' and c['type']=='minecraft:uniform'
                    assert 1<=c['min']<=c['max']<=16
            else:
                assert e['type']=='minecraft:empty'


def main():
    templates=set()
    salts=set()
    sets=list((ROOT/'worldgen/structure_set').glob('*.json'))
    assert len(sets)==4
    for p in sorted(sets):
        data=load(p)
        placement=data['placement']
        assert placement['type']=='minecraft:random_spread'
        assert placement['spacing']>placement['separation']>=8
        assert placement['salt'] not in salts
        salts.add(placement['salt'])
        for entry in data['structures']:
            structure=load(resource(entry['structure'],'worldgen/structure'))
            assert structure['type']=='minecraft:jigsaw' and structure['size']==0
            assert structure['project_start_to_heightmap']=='WORLD_SURFACE_WG'
            assert load(resource(structure['biomes'].removeprefix('#'),'tags/worldgen/biome'))['values']
            assert structure['horizon:start_checks']['liquid']=='top'
            pool=load(resource(structure['start_pool'],'worldgen/template_pool'))
            assert pool['fallback']=='minecraft:empty' and pool['elements']
            for e in pool['elements']:
                assert e['weight']>0
                t=e['element']
                assert t['projection']=='rigid' and t['processors']=='minecraft:empty'
                path=resource(t['location'],'structure','.nbt')
                assert path not in templates
                templates.add(path)
    assert len(templates)==5
    all_tables=Counter()
    for p in sorted(templates):
        all_tables.update(inspect_template(p))
    assert sum(all_tables.values())==38 and len(all_tables)==5
    for p in all_tables:
        validate_loot(p)
    print('Verified',len(sets),'structure sets,',len(templates),'templates,',
          sum(all_tables.values()),'accessible chests,',len(all_tables),'loot tables')


if __name__=='__main__':
    main()
