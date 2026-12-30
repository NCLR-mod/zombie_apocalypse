"""Decode generated structure NBT independently and verify the worldgen/loot graph."""
from pathlib import Path
from io import BytesIO
import gzip, struct, json
ROOT=Path(__file__).resolve().parent.parent/'data'/'zombie_apocalypse'

def read_exact(f,n):
    x=f.read(n)
    assert len(x)==n
    return x

def read_num(f,fmt):
    return struct.unpack(fmt,read_exact(f,struct.calcsize(fmt)))[0]

def read_str(f):
    return read_exact(f,read_num(f,'>H')).decode()

def read_val(f,tag):
    if tag==3:return read_num(f,'>i')
    if tag==4:return read_num(f,'>q')
    if tag==8:return read_str(f)
    if tag==9:
        child=read_num(f,'>B'); count=read_num(f,'>i')
        assert 0<=count<=200000
        return [read_val(f,child) for _ in range(count)]
    if tag==10:
        out={}
        while (child:=read_num(f,'>B'))!=0:
            name=read_str(f)
            assert name not in out
            out[name]=read_val(f,child)
        return out
    raise AssertionError(f'unsupported tag {tag}')

def resource(ref,folder,suffix='.json'):
    ns,name=ref.split(':',1)
    assert ns=='zombie_apocalypse'
    p=ROOT/folder/(name+suffix)
    assert p.is_file(),p
    return p

def load(p):return json.loads(p.read_text())

def main():
    loot_tables=set()
    templates=set()
    for p in sorted((ROOT/'worldgen/structure_set').glob('*.json')):
        st=load(p)
        sp=st['placement']
        assert sp['type']=='minecraft:random_spread' and sp['spacing']>sp['separation']>0
        for entry in st['structures']:
            data=load(resource(entry['structure'],'worldgen/structure'))
            assert data['type']=='minecraft:jigsaw' and data['size']==0
            assert load(resource(data['biomes'].removeprefix('#'),'tags/worldgen/biome'))['values']
            pool=load(resource(data['start_pool'],'worldgen/template_pool'))
            assert pool['elements']
            for element in pool['elements']:
                assert element['weight']>0
                templates.add(resource(element['element']['location'],'structure','.nbt'))
    assert len(templates)==4
    overall=0
    for p in sorted(templates):
        f=BytesIO(gzip.decompress(p.read_bytes()))
        assert read_num(f,'>B')==10
        assert read_str(f)==''
        t=read_val(f,10)
        assert f.read()==b''
        assert t['DataVersion']==5023
        size=t['size']; assert len(size)==3 and all(0<x<=64 for x in size)
        palette=t['palette']; assert palette and all(q['Name'].startswith('minecraft:') for q in palette)
        occupied=set(); chests=0
        for block in t['blocks']:
            pos=tuple(block['pos'])
            assert len(pos)==3 and all(0<=v<m for v,m in zip(pos,size)) and pos not in occupied
            occupied.add(pos)
            assert 0<=block['state']<len(palette)
            if 'nbt' in block:
                assert palette[block['state']]['Name']=='minecraft:chest'
                assert block['nbt']['id']=='minecraft:chest'
                loot_tables.add(resource(block['nbt']['LootTable'],'loot_table'))
                chests+=1
        assert chests>=6 and not t['entities']
        overall+=chests
        print(p.stem, size, len(occupied),'valid blocks,',chests,'loot containers')
    assert overall==36 and len(loot_tables)==4
    for p in loot_tables:
        loot=load(p)
        assert loot['type']=='minecraft:chest' and loot['pools']
        for pool in loot['pools']:
            assert any(x['type']=='minecraft:empty' for x in pool['entries'])
            for entry in pool['entries']:
                assert entry['weight']>0
                if entry['type']=='minecraft:item' and entry['name'].startswith('zombie_apocalypse:'):
                    resource(entry['name'],'horizon/item') if not entry['name'].endswith(':medicine_table') else resource(entry['name'],'horizon/block')
    print('Verified',len(templates),'templates,',overall,'chests,',len(loot_tables),'loot tables')
if __name__=='__main__':main()
