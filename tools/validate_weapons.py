"""Check original equipment content graph, recipes, durability and loot IDs."""
from pathlib import Path
import json
import re
ROOT=Path(__file__).resolve().parents[1]
NS='zombie_apocalypse'
DATA=ROOT/'data'/NS
ASSETS=ROOT/'assets'/NS
ITEMS=('patrol_blade','field_launcher','rescue_bolt')

def read(p):
    return json.loads(p.read_text(encoding='utf-8'))

def main():
    rules=(ROOT/'src/weapon_rules.rs').read_text()
    cap=int(re.search(r'LAUNCHER_DURABILITY: u32 = (\d+)',rules).group(1))
    for id in ITEMS:
        definition=read(DATA/'horizon/item'/f'{id}.json')
        assert definition['template'].startswith('minecraft:')
        assert definition['max_stack_size']==(64 if id=='rescue_bolt' else 1)
        if id=='field_launcher':
            assert definition['components']['minecraft:max_damage']==cap
            assert definition['components']['minecraft:damage']==0
        item=read(ASSETS/'items'/f'{id}.json')
        model=item['model']['model']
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
        assert all(x['item'].startswith('minecraft:') for x in recipe['key'].values())
        assert recipe['result']['id']==f'{NS}:{id}'
        assert recipe['result']['count']==(2 if id=='rescue_bolt' else 1)
        print(id,'definition, models, translations and recipe validated')
    loot='\n'.join(p.read_text() for p in (DATA/'loot_table/chests').glob('*.json'))
    assert all(f'"{NS}:{id}"' in loot for id in ITEMS)
    print('All equipment IDs also occur in native supply caches.')
if __name__=='__main__':
    main()
