"""Check original equipment graph: recipes, durability, loot and native models."""
from pathlib import Path
import json
import re
ROOT=Path(__file__).resolve().parents[1]
NS='zombie_apocalypse'
DATA=ROOT/'data'/NS
ASSETS=ROOT/'assets'/NS
CAPS={'field_launcher':'LAUNCHER_DURABILITY','scout_launcher':'SCOUT_DURABILITY',
      'heavy_launcher':'HEAVY_DURABILITY','rescue_axe':'AXE_DURABILITY'}
AMMO={'rescue_bolt','reinforced_bolt'}
ITEMS=sorted(set(CAPS)|AMMO|{'patrol_blade'})

def read(p):
    return json.loads(p.read_text(encoding='utf-8'))

def main():
    rules=(ROOT/'src/weapon_rules.rs').read_text()
    graph={}
    for id in ITEMS:
        definition=read(DATA/'horizon/item'/f'{id}.json')
        assert definition['template'].startswith('minecraft:')
        assert definition['max_stack_size']==(64 if id in AMMO else 1)
        if id in CAPS:
            cap=int(re.search(rf'{CAPS[id]}\s*:\s*u32\s*=\s*(\d+)',rules).group(1))
            assert definition['components']['minecraft:max_damage']==cap
            assert definition['components']['minecraft:damage']==0
        elif id=='patrol_blade':
            assert definition['components']['minecraft:max_damage']==400
        model=read(ASSETS/'items'/f'{id}.json')['model']['model']
        assert model==f'{NS}:item/{id}'
        assert all(v.startswith('minecraft:item/') for v in read(ASSETS/'models/item'/f'{id}.json')['textures'].values())
        for lang in ('en_us','zh_cn','th_th'):
            assert read(ASSETS/'lang'/f'{lang}.json')[f'item.{NS}.{id}']
        recipe=read(DATA/'recipe'/f'{id}.json')
        assert recipe['type']=='minecraft:crafting_shaped' and 1<=len(recipe['pattern'])<=3
        assert 1<=len(recipe['pattern'][0])<=3
        assert all(len(row)==len(recipe['pattern'][0]) for row in recipe['pattern'])
        symbols=set(''.join(recipe['pattern']))-{' '}
        assert symbols==set(recipe['key'])
        graph[id]=set()
        for value in recipe['key'].values():
            item=value['item']
            if item.startswith(f'{NS}:'):
                dependency=item.split(':',1)[1]
                assert dependency in ITEMS and (DATA/'horizon/item'/f'{dependency}.json').exists()
                graph[id].add(dependency)
            else:
                assert item.startswith('minecraft:')
        assert recipe['result']['id']==f'{NS}:{id}'
        assert recipe['result']['count']==(2 if id in AMMO else 1)
        print(id,'definition, models, translations and recipe validated')
    def visit(id,ancestors):
        assert id not in ancestors, ('circular equipment recipe',id,ancestors)
        for dependency in graph[id]:
            visit(dependency,ancestors|{id})
    for id in ITEMS:
        visit(id,set())
    assert graph['heavy_launcher']=={'field_launcher'}
    assert graph['reinforced_bolt']=={'rescue_bolt'}
    loot='\n'.join(p.read_text() for p in (DATA/'loot_table/chests').glob('*.json'))
    assert all(f'"{NS}:{id}"' in loot for id in ITEMS)
    print('Acyclic equipment progression; all equipment IDs occur in native supply caches.')
if __name__=='__main__':
    main()
