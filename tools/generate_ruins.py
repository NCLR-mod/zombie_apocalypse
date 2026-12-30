"""Generate original abandoned districts from vanilla block palettes.
Run from any directory. All data is deterministic and generated into the mod's data tree.
"""
from pathlib import Path
import gzip, struct, json, random

ROOT=Path(__file__).resolve().parent.parent/'data'/'zombie_apocalypse'
def dump(path,data):
    p=ROOT/path
    p.parent.mkdir(parents=True,exist_ok=True)
    p.write_text(json.dumps(data,indent=2,ensure_ascii=False)+'\n')

def strbin(s):
    raw=s.encode('utf-8')
    return struct.pack('>H',len(raw))+raw

def val(t,v):
    if t==3: return struct.pack('>i',v)
    if t==4: return struct.pack('>q',v)
    if t==8: return strbin(v)
    if t==9:
        child,items=v
        return bytes([child])+struct.pack('>i',len(items))+b''.join(val(child,x) for x in items)
    if t==10: return b''.join(bytes([typ])+strbin(k)+val(typ,x) for k,(typ,x) in v.items())+b'\0'
    raise ValueError(t)

class District:
    def __init__(self,name,width,depth,seed):
        self.name=name
        self.size=(width,16,depth)
        self.blocks={}
        self.rng=random.Random(seed)
        self.chests=[]
    def put(self,x,y,z,name,properties=None,nbt=None):
        assert all(0<=v<bound for v,bound in zip((x,y,z),self.size)), (self.name,x,y,z)
        if ':' not in name: name='minecraft:'+name
        self.blocks[(x,y,z)]=(name,tuple(sorted((properties or {}).items())),nbt)
    def fill(self,x0,y0,z0,x1,y1,z1,name):
        for y in range(y0,y1+1):
            for z in range(z0,z1+1):
                for x in range(x0,x1+1):
                    self.put(x,y,z,name)
    def clear(self,x,z,w,d,h):
        self.fill(x,1,z,x+w-1,h,z+d-1,'air')
    def pavement(self):
        w,_,d=self.size
        # Patchy paved plot, with ruined asphalt roads and center markings.
        for z in range(d):
            for x in range(w):
                road=(w//2-3<=x<=w//2+3 or d//2-2<=z<=d//2+2)
                p=self.rng.random()
                if road:
                    b='gray_concrete' if p>.13 else 'cracked_stone_bricks'
                    if x==w//2 and z%5<2 or z==d//2 and x%5<2: b='white_concrete' if p>.16 else b
                else:
                    b='stone_bricks' if p>.16 else 'mossy_cobblestone'
                    if p<.04: b='coarse_dirt'
                self.put(x,0,z,b)
        # Explicitly remove obstructing vegetation only on the streets.
        self.fill(w//2-3,1,0,w//2+3,4,d-1,'air')
        self.fill(0,1,d//2-2,w-1,4,d//2+2,'air')
    def chest(self,x,y,z,kind,facing='north'):
        self.put(x,y,z,'chest',{'facing':facing,'type':'single','waterlogged':'false'},
            {'id':(8,'minecraft:chest'),'LootTable':(8,'zombie_apocalypse:chests/'+kind)})
        self.chests.append(((x,y,z),kind))
    def building(self,x,z,w,d,floors,wall,role):
        roof=1+floors*4
        self.clear(x,z,w,d,min(roof+2,15))
        self.fill(x,0,z,x+w-1,0,z+d-1,'stone_bricks')
        # Leave entrances and irregular, sparse damage while keeping load-bearing walls readable.
        for f in range(floors):
            ground=1+f*4
            for y in range(ground,ground+3):
                for xx in range(x,x+w):
                    for zz in range(z,z+d):
                        if xx not in (x,x+w-1) and zz not in (z,z+d-1): continue
                        window= y==ground+1 and ((xx-x)%3==1 if zz in (z,z+d-1) else (zz-z)%3==1)
                        if window:
                            self.put(xx,y,zz,'glass' if self.rng.random()>.45 else 'air')
                        elif self.rng.random()<.065 and y!=ground:
                            self.put(xx,y,zz,'air')
                        else: self.put(xx,y,zz,wall if self.rng.random()>.12 else 'cracked_stone_bricks')
            if f<floors-1:
                # Interior stair shaft and hand-built diagonal stairs.
                self.fill(x+1,ground+3,z+1,x+w-2,ground+3,z+d-2,'spruce_planks')
                for step in range(4):
                    self.put(x+2+step,ground+step,z+1,'stone_brick_stairs',
                             {'facing':'east','half':'bottom','shape':'straight','waterlogged':'false'})
                    for dy in (1,2):
                        if ground+step+dy<roof:
                            self.put(x+2+step,ground+step+dy,z+1,'air')
                self.chest(x+w-3,ground,z+d-3,'residential','south')
        for xx in range(x,x+w):
            for zz in range(z,z+d):
                if self.rng.random()>.16 or xx in (x,x+w-1) or zz in (z,z+d-1):
                    self.put(xx,roof,zz,'stone_bricks')
        # Front entrance opening on the south side.
        for xx in (x+w//2-1,x+w//2):
            for y in (1,2):
                self.put(xx,y,z+d-1,'air')
                self.put(xx,y,z,'air')
        self.chest(x+w-3,1,z+2,role,'south')
        self.chest(x+2,1,z+d-3,role,'north')
        if role=='clinic':
            self.put(x+2,2,z,'red_concrete')
            self.put(x+3,2,z,'red_concrete')
            self.put(x+4,2,z,'red_concrete')
            self.put(x+3,1,z,'red_concrete')
            self.put(x+3,3,z,'red_concrete')
            self.put(x+w-2,1,z+3,'crafting_table')
        if role=='supplies':
            self.fill(x+2,1,z+2,x+2,2,z+4,'barrel')
        if role=='workshop':
            self.put(x+2,1,z+2,'crafting_table')
            self.put(x+3,1,z+2,'furnace')
        # Rubble is real vanilla blocks, not loose entities.
        for _ in range(5):
            xx=self.rng.randrange(x+1,x+w-1);zz=self.rng.randrange(z+1,z+d-1)
            if (xx,1,zz) not in self.blocks or self.blocks[(xx,1,zz)][0]=='minecraft:air':
                self.put(xx,1,zz,'cobblestone')
    def vehicle(self,x,z,axis='z'):
        # Wrecked transport built from blocks, no extra entity ticking.
        for dz in range(5):
            for dx in range(3):
                self.put(x+dx,1,z+dz,'gray_concrete')
        for dz in (0,4):
            for dx in (0,2):
                self.put(x+dx,1,z+dz,'black_concrete')
        for dz in range(1,4):
            self.put(x,2,z+dz,'white_concrete')
            self.put(x+2,2,z+dz,'white_concrete')
        self.put(x+1,2,z+1,'glass')
        self.put(x+1,2,z+3,'gray_concrete')
    def write(self):
        for pos,kind in self.chests:
            assert self.blocks[pos][0]=='minecraft:chest' and self.blocks[pos][2]['LootTable'][1].endswith(kind)
        palette=[]; lookup={}; blocks=[]
        # Deterministic order, no duplicate block coordinates.
        for pos,(name,props,nbt) in sorted(self.blocks.items(),key=lambda kv:(kv[0][1],kv[0][2],kv[0][0])):
            k=(name,props)
            if k not in lookup:
                lookup[k]=len(palette)
                state={'Name':(8,name)}
                if props: state['Properties']=(10,{a:(8,b) for a,b in props})
                palette.append(state)
            block={'pos':(9,(3,pos)),'state':(3,lookup[k])}
            if nbt: block['nbt']=(10,nbt)
            blocks.append(block)
        t={'DataVersion':(3,5023),'size':(9,(3,self.size)),'palette':(9,(10,palette)),
           'blocks':(9,(10,blocks)),'entities':(9,(10,[]))}
        p=ROOT/'structure'/f'{self.name}.nbt';p.parent.mkdir(parents=True,exist_ok=True)
        p.write_bytes(gzip.compress(b'\x0a\x00\x00'+val(10,t),mtime=0))
        print(self.name,self.size,len(blocks),'blocks',len(self.chests),'loot chests',p.stat().st_size,'bytes')

def town(name,style,seed):
    a=District(name,40,40,seed);a.pavement()
    a.building(2,2,13,14,2,'bricks','clinic' if style==0 else 'residential')
    a.building(25,2,13,14,3,'light_gray_concrete','residential')
    a.building(2,25,13,13,1,'stone_bricks','supplies')
    a.building(25,25,13,13,2,'gray_concrete','workshop' if style==0 else 'clinic')
    a.vehicle(19,4);a.vehicle(18,26)
    # Abandoned barricades near intersections, with passable gaps.
    for x in (16,17,22,23):
        a.put(x,1,23,'cobblestone_wall')
    a.write()

def outpost():
    a=District('roadside_outpost',24,24,83);a.pavement()
    a.building(1,1,7,9,1,'stone_bricks','supplies')
    a.building(16,1,7,9,1,'bricks','clinic')
    a.building(1,16,7,7,1,'gray_concrete','workshop')
    a.vehicle(11,3)
    a.write()

def survivor_station():
    # A small original, block-built rest stop with medical and workshop rooms.
    a=District('survivor_station',24,24,105)
    a.pavement()
    a.building(1,1,8,8,1,'stone_bricks','clinic')
    a.building(15,1,8,8,1,'gray_concrete','workshop')
    a.vehicle(10,15)
    a.chest(3,1,16,'supplies')
    a.chest(20,1,16,'residential')
    for x in (1,2,3,4,5,18,19,20,21,22):
        a.put(x,1,22,'cobblestone_wall')
    a.write()

def pool(name,templates):
    return {'fallback':'minecraft:empty','elements':[{'weight':weight,'element':{
        'element_type':'minecraft:single_pool_element','location':'zombie_apocalypse:'+template,
        'processors':'minecraft:empty','projection':'rigid'}} for template,weight in templates]}

def structure(name,spacing,separation,salt,templates,terrain_range):
    dump('worldgen/template_pool/'+name+'.json',pool(name,templates))
    dump('worldgen/structure/'+name+'.json',{
        'type':'minecraft:jigsaw','biomes':'#zombie_apocalypse:has_ruins','step':'surface_structures',
        'spawn_overrides':{},'terrain_adaptation':'beard_box','start_pool':'zombie_apocalypse:'+name,
        'size':0,'start_height':{'absolute':0},'project_start_to_heightmap':'WORLD_SURFACE_WG',
        'max_distance_from_center':96,'use_expansion_hack':False,
        'horizon:start_checks':{'liquid':'top','terrain_radius':2 if name=='ruined_district' else 1,
            'terrain_range':terrain_range,'min_y':60,'max_y':130}})
    dump('worldgen/structure_set/'+name+'.json',{'structures':[{'structure':'zombie_apocalypse:'+name,'weight':1}],
        'placement':{'type':'minecraft:random_spread','spacing':spacing,'separation':separation,'salt':salt}})

def item(name,weight,min_n=1,max_n=1):
    if ':' not in name: name='minecraft:'+name
    out={'type':'minecraft:item','name':name,'weight':weight}
    if max_n>1:out['functions']=[{'function':'minecraft:set_count','count':{'type':'minecraft:uniform','min':min_n,'max':max_n}}]
    return out

def loot(name,entries,rare):
    dump('loot_table/chests/'+name+'.json',{'type':'minecraft:chest','pools':[
        {'rolls':{'type':'minecraft:uniform','min':2,'max':4},'entries':entries+[{'type':'minecraft:empty','weight':8}]},
        {'rolls':1,'entries':rare+[{'type':'minecraft:empty','weight':20}]}]})

if __name__=='__main__':
    town('ruined_district_a',0,42);town('ruined_district_b',1,73);outpost();survivor_station()
    dump('tags/worldgen/biome/has_ruins.json',{'replace':False,'values':[
        'minecraft:plains','minecraft:sunflower_plains','minecraft:savanna','minecraft:desert','minecraft:meadow']})
    structure('ruined_district',24,10,4271101,[('ruined_district_a',1),('ruined_district_b',1)],12)
    structure('roadside_outpost',16,7,4271102,[('roadside_outpost',1),('survivor_station',1)],10)
    loot('clinic',[item('zombie_apocalypse:medicine_vials',12,1,3),item('zombie_apocalypse:medicine_vials_pure_water',10,1,2),
        item('paper',6,1,3),item('glass_bottle',8,1,3),item('zombie_apocalypse:blood_clot',4,1,2)],
        [item('zombie_apocalypse:antibiotics',9),item('zombie_apocalypse:medicine_table',2),item('golden_apple',2)])
    loot('residential',[item('bread',12,1,3),item('apple',9,1,3),item('coal',7,1,4),item('string',6,1,3),
        item('leather',5,1,3),item('torch',7,2,5)], [item('iron_ingot',6,1,2),item('golden_apple',1)])
    loot('supplies',[item('bread',12,2,5),item('cooked_beef',8,1,3),item('baked_potato',10,1,4),
        item('arrow',8,2,7),item('coal',6,1,4),item('torch',7,2,6)], [item('bow',6),item('crossbow',2),item('shield',2)])
    loot('workshop',[item('iron_nugget',9,2,7),item('iron_ingot',5,1,2),item('copper_ingot',9,2,5),
        item('stick',10,2,5),item('iron_chain',3,1,2),item('redstone',5,1,4)],
        [item('zombie_apocalypse:patrol_blade',2),item('iron_sword',3),item('stone_pickaxe',5),item('iron_axe',2),item('iron_shovel',2)])
