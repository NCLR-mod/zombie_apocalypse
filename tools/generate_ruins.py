"""Generate this project's original vanilla-block emergency structures.

No imported maps, copied templates or custom textures. NBT is compact,
deterministic, and contains only static blocks and lazy loot-table chests.
"""
from pathlib import Path
from io import BytesIO
import gzip
import json
import random
import struct

ROOT = Path(__file__).resolve().parents[1] / 'data' / 'zombie_apocalypse'


def dump(path, value):
    p = ROOT / path
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(json.dumps(value, indent=2, ensure_ascii=False) + '\n', encoding='utf-8')


def string(s):
    b = s.encode('utf-8')
    return struct.pack('>H', len(b)) + b


def tag(t, v):
    if t == 3:
        return struct.pack('>i', v)
    if t == 8:
        return string(v)
    if t == 9:
        child, entries = v
        return bytes([child]) + struct.pack('>i', len(entries)) + b''.join(tag(child, x) for x in entries)
    if t == 10:
        return b''.join(bytes([child]) + string(k) + tag(child, x) for k, (child, x) in v.items()) + b'\0'
    raise ValueError(t)


class Plot:
    def __init__(self, name, width, depth, height, seed):
        self.name, self.size = name, (width, height, depth)
        self.rng = random.Random(seed)
        self.blocks = {}
        self.chests = {}

    def put(self, x, y, z, name, properties=None, nbt=None):
        pos = (x, y, z)
        assert all(0 <= v < bound for v, bound in zip(pos, self.size)), (self.name, pos)
        assert pos not in self.chests, ('overwriting loot chest', self.name, pos)
        if ':' not in name:
            name = 'minecraft:' + name
        self.blocks[pos] = (name, tuple(sorted((properties or {}).items())), nbt)

    def fill(self, x0, y0, z0, x1, y1, z1, name):
        for y in range(y0, y1 + 1):
            for z in range(z0, z1 + 1):
                for x in range(x0, x1 + 1):
                    self.put(x, y, z, name)

    def pavement(self, crossing=True):
        w, _, d = self.size
        for z in range(d):
            for x in range(w):
                road = abs(x-w//2) <= 2 or (crossing and abs(z-d//2) <= 2)
                r = self.rng.random()
                block = ('gray_concrete' if r > .12 else 'cracked_stone_bricks') if road else (
                    'stone_bricks' if r > .20 else 'mossy_cobblestone' if r > .05 else 'coarse_dirt')
                if road and r > .12 and (x == w//2 and z%6 < 2 or crossing and z == d//2 and x%6 < 2):
                    block = 'white_concrete'
                self.put(x, 0, z, block)
                if road:
                    self.put(x, 1, z, 'air')
                    self.put(x, 2, z, 'air')
                    self.put(x, 3, z, 'air')

    def chest(self, x, y, z, role, facing='south'):
        self.put(x, y, z, 'chest', {'facing': facing, 'type': 'single', 'waterlogged': 'false'},
                 {'id': (8, 'minecraft:chest'), 'LootTable': (8, 'zombie_apocalypse:chests/' + role)})
        self.chests[(x, y, z)] = role
        dx,dz={'north':(0,-1),'south':(0,1),'east':(1,0),'west':(-1,0)}[facing]
        # Explicitly clear outside cache approaches, but never erase authored blocks.
        for yy in (y,y+1):
            if (x+dx,yy,z+dz) not in self.blocks:
                self.put(x+dx,yy,z+dz,'air')
        if (x,y+1,z) not in self.blocks:
            self.put(x,y+1,z,'air')

    def room(self, x, z, w, d, floors, wall, role):
        """Walkable floors and ground-level entrances; only two stories max."""
        assert w >= 7 and d >= 7 and floors in (1, 2)
        roof = floors * 4
        # Clear only occupied volume rather than clearing the entire plot.
        self.fill(x, 1, z, x+w-1, roof, z+d-1, 'air')
        self.fill(x, 0, z, x+w-1, 0, z+d-1, 'stone_bricks')
        for f in range(floors):
            base = 1 + f*4
            for y in range(base, base+3):
                for xx in range(x, x+w):
                    for zz in range(z, z+d):
                        if xx not in (x, x+w-1) and zz not in (z, z+d-1):
                            continue
                        side_index = xx-x if zz in (z, z+d-1) else zz-z
                        if y == base+1 and side_index % 3 == 1:
                            block = 'glass' if self.rng.random() > .55 else 'air'
                        elif y > base and self.rng.random() < .055:
                            block = 'air'
                        else:
                            block = wall if self.rng.random() > .12 else 'cracked_stone_bricks'
                        self.put(xx, y, zz, block)
            if f < floors-1:
                self.fill(x, base+3, z, x+w-1, base+3, z+d-1, 'spruce_planks')
        # Sparse roof damage, retaining the perimeter. Roof at y=4/8.
        for xx in range(x, x+w):
            for zz in range(z, z+d):
                if self.rng.random() > .12 or xx in (x, x+w-1) or zz in (z, z+d-1):
                    self.put(xx, roof, zz, 'stone_bricks')
        # Two exits and access to the interior.
        for xx in (x+w//2-1, x+w//2):
            for y in (1, 2):
                self.put(xx, y, z, 'air')
                self.put(xx, y, z+d-1, 'air')
        if floors == 2:
            # Straight flight rising towards the east, with two-block headroom.
            for i in range(4):
                sx, sy, sz = x+1+i, 1+i, z+1
                for head in (1, 2):
                    self.put(sx, sy+head, sz, 'air')
                # Fill underneath the stair so it isn't floating.
                for y in range(1, sy):
                    self.put(sx, y, sz, 'stone_bricks')
                self.put(sx, sy, sz, 'stone_brick_stairs',
                         {'facing':'east','half':'bottom','shape':'straight','waterlogged':'false'})
            self.chest(x+w-3, 5, z+d-3, 'residential', 'north')
        self.chest(x+w-2, 1, z+2, role, 'west')
        self.chest(x+1, 1, z+d-3, role, 'east')
        if role == 'clinic':
            # Block-built medical cross, above an entrance rather than blocking it.
            for dx in (-1, 0, 1):
                self.put(x+w//2+dx, 3, z, 'red_concrete')
            self.put(x+w//2, 4, z, 'red_concrete')
            self.put(x+w-2, 1, z+d-2, 'crafting_table')
        elif role == 'workshop':
            self.put(x+1, 1, z+2, 'crafting_table')
            self.put(x+2, 1, z+2, 'furnace')
        elif role == 'supplies':
            self.fill(x+w-2, 1, z+d-3, x+w-2, 1, z+d-2, 'barrel')

    def wreck(self, x, z):
        for dz in range(4):
            for dx in range(3):
                self.put(x+dx, 1, z+dz, 'gray_concrete')
        for dz in (0, 3):
            for dx in (0, 2):
                self.put(x+dx, 1, z+dz, 'black_concrete')
        self.put(x, 2, z+1, 'white_concrete')
        self.put(x+2, 2, z+1, 'white_concrete')
        self.put(x+1, 2, z+1, 'glass')
        self.put(x+1, 2, z+2, 'gray_concrete')

    def write(self):
        palette, lookup, blocks = [], {}, []
        for pos, (name, props, nbt) in sorted(self.blocks.items(), key=lambda kv:(kv[0][1],kv[0][2],kv[0][0])):
            key = (name, props)
            if key not in lookup:
                lookup[key] = len(palette)
                state = {'Name': (8, name)}
                if props:
                    state['Properties'] = (10, {a:(8,b) for a,b in props})
                palette.append(state)
            block = {'pos': (9,(3,pos)), 'state': (3,lookup[key])}
            if nbt:
                assert name == 'minecraft:chest'
                block['nbt'] = (10,nbt)
            blocks.append(block)
        data = {'DataVersion':(3,5023), 'size':(9,(3,self.size)), 'palette':(9,(10,palette)),
                'blocks':(9,(10,blocks)), 'entities':(9,(10,[]))}
        p=ROOT/'structure'/f'{self.name}.nbt'
        p.parent.mkdir(parents=True, exist_ok=True)
        out = BytesIO()
        with gzip.GzipFile(filename='', mode='wb', fileobj=out, mtime=0) as f:
            f.write(b'\x0a\x00\x00'+tag(10,data))
        p.write_bytes(out.getvalue())
        print(self.name, self.size, len(blocks), 'blocks,', len(self.chests), 'chests')


def district(name, swap, seed):
    a = Plot(name, 32, 32, 10, seed); a.pavement()
    a.room(1,1,12,12,2,'bricks','clinic' if not swap else 'residential')
    a.room(19,1,12,12,2,'light_gray_concrete','residential')
    a.room(1,19,12,12,1,'stone_bricks','supplies')
    a.room(19,19,12,12,2,'gray_concrete','workshop' if not swap else 'clinic')
    a.wreck(15,4); a.wreck(15,24)
    for x in (14,18):
        a.put(x,1,20,'cobblestone_wall')
    a.write()


def outpost():
    a = Plot('roadside_outpost', 24, 22, 7, 83); a.pavement(False)
    a.room(1,1,8,9,1,'stone_bricks','supplies')
    a.room(16,1,7,9,1,'bricks','clinic')
    a.room(1,13,8,8,1,'gray_concrete','workshop')
    a.wreck(11,14)
    a.write()


def survivor_station():
    a = Plot('survivor_station', 24, 22, 7, 105); a.pavement(False)
    a.room(1,1,8,8,1,'stone_bricks','clinic')
    a.room(15,1,8,8,1,'gray_concrete','workshop')
    # Small fenced supply yard and open path, not a copied landmark.
    for x in range(1,23):
        if x not in (11,12,13):
            a.put(x,1,20,'cobblestone_wall')
    a.chest(3,1,15,'supplies')
    a.chest(20,1,15,'residential')
    a.wreck(10,11)
    a.write()


def emergency_depot():
    a = Plot('emergency_depot', 18, 18, 9, 209); a.pavement(False)
    a.room(1,1,7,8,1,'gray_concrete','depot')
    # Open-air loading bay with two caches and a collapsed watch platform.
    a.fill(11,1,2,16,1,7,'air')
    for x,z in ((11,2),(16,2),(11,7),(16,7)):
        a.fill(x,1,z,x,4,z,'stone_bricks')
    a.fill(11,4,2,16,4,7,'spruce_planks')
    for x in (12,13,14,15):
        a.put(x,4,6,'air')
    a.chest(13,1,4,'depot')
    a.chest(15,1,6,'supplies')
    a.wreck(8,12)
    for x in range(1,8):
        a.put(x,1,15,'cobblestone_wall')
    a.write()


def structure(name, spacing, separation, salt, templates, terrain_range, terrain_radius=None):
    dump('worldgen/template_pool/'+name+'.json', {
        'fallback':'minecraft:empty','elements':[{'weight':weight,'element':{
            'element_type':'minecraft:single_pool_element','location':'zombie_apocalypse:'+t,
            'processors':'minecraft:empty','projection':'rigid'}} for t,weight in templates]})
    dump('worldgen/structure/'+name+'.json',{
        'type':'minecraft:jigsaw','biomes':'#zombie_apocalypse:has_ruins','step':'surface_structures',
        'spawn_overrides':{},'terrain_adaptation':'beard_box','start_pool':'zombie_apocalypse:'+name,
        'size':0,'start_height':{'absolute':0},'project_start_to_heightmap':'WORLD_SURFACE_WG',
        'max_distance_from_center':64,'use_expansion_hack':False,
        'horizon:start_checks':{'liquid':'top','terrain_radius':terrain_radius if terrain_radius is not None else (2 if name=='ruined_district' else 1),
                                'terrain_range':terrain_range,'min_y':60,'max_y':130}})
    dump('worldgen/structure_set/'+name+'.json',{
        'structures':[{'structure':'zombie_apocalypse:'+name,'weight':1}],
        'placement':{'type':'minecraft:random_spread','spacing':spacing,'separation':separation,'salt':salt}})


def item(name, weight, low=1, high=1):
    if ':' not in name:
        name='minecraft:'+name
    entry={'type':'minecraft:item','name':name,'weight':weight}
    if low!=1 or high!=1:
        entry['functions']=[{'function':'minecraft:set_count','count':
                             {'type':'minecraft:uniform','min':low,'max':high}}]
    return entry


def loot(name, entries, rare, rolls=(2,4), empty=18):
    dump('loot_table/chests/'+name+'.json', {'type':'minecraft:chest','pools':[
        {'rolls':{'type':'minecraft:uniform','min':rolls[0],'max':rolls[1]},
         'entries':entries+[{'type':'minecraft:empty','weight':8}]},
        {'rolls':1,'entries':rare+[{'type':'minecraft:empty','weight':empty}]}]})


def main():
    district('ruined_district_a',False,42); district('ruined_district_b',True,73)
    outpost(); survivor_station(); emergency_depot()
    dump('tags/worldgen/biome/has_ruins.json',{'replace':False,'values':[
        'minecraft:plains','minecraft:sunflower_plains','minecraft:savanna','minecraft:desert','minecraft:meadow']})
    structure('ruined_district',28,12,4271101,[('ruined_district_a',1),('ruined_district_b',1)],10)
    structure('roadside_outpost',20,8,4271102,[('roadside_outpost',1)],10)
    structure('survivor_station',32,12,4271104,[('survivor_station',1)],8)
    structure('emergency_depot',34,14,4271103,[('emergency_depot',1)],8)
    loot('clinic',[item('zombie_apocalypse:medicine_vials',12,1,2),item('zombie_apocalypse:medicine_vials_pure_water',10,1,2),
        item('zombie_apocalypse:field_dressing',5,1,2),item('paper',6,1,3),item('glass_bottle',8,1,3),item('zombie_apocalypse:blood_clot',4,1,2)],
        [item('zombie_apocalypse:antibiotics',9),item('zombie_apocalypse:medicine_table',2),item('golden_apple',2)])
    loot('residential',[item('bread',12,1,3),item('apple',9,1,3),item('coal',7,1,4),item('string',6,1,3),
        item('leather',5,1,3),item('torch',7,2,5)], [item('iron_ingot',6,1,2),item('golden_apple',1)])
    loot('supplies',[item('bread',12,2,5),item('cooked_beef',8,1,3),item('baked_potato',10,1,4),
        item('arrow',8,2,7),item('coal',6,1,4),item('torch',7,2,6)], [item('bow',6),item('crossbow',2),item('shield',2)])
    loot('workshop',[item('iron_nugget',9,2,7),item('iron_ingot',5,1,2),item('copper_ingot',9,2,5),
        item('stick',10,2,5),item('flint',3,1,2),item('redstone',5,1,4)],
        [item('zombie_apocalypse:patrol_blade',3),item('iron_sword',2),item('stone_pickaxe',5),item('iron_axe',2),item('iron_shovel',2),
         item('zombie_apocalypse:scout_launcher',2),item('zombie_apocalypse:rescue_axe',2)])
    loot('depot',[item('zombie_apocalypse:rescue_bolt',8,3,8),item('arrow',8,4,10),item('bread',8,1,3),item('iron_ingot',5,1,3),
        item('torch',8,2,5),item('leather',5,1,3),item('zombie_apocalypse:medicine_vials_pure_water',3),
        item('zombie_apocalypse:reinforced_bolt',3,1,3)],
        [item('zombie_apocalypse:field_launcher',3),item('crossbow',3),item('iron_sword',3),item('shield',3),item('zombie_apocalypse:antibiotics',2)],
        rolls=(2,3),empty=28)


if __name__ == '__main__':
    main()
