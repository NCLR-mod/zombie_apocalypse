"""Original larger survivable landmarks assembled from native blocks.

No imported buildings, copied schematics, entity spawns or new images.
Sparse native placement is bounded, with traversable stair flights,
open entries and lazy loot caches. Keep existing small ruins unchanged.
"""
from generate_ruins import Plot, structure, loot, item

AIR='air'


def urban_plot(name,w,d,h,seed,crossing=True):
    a=Plot(name,w,d,h,seed)
    a.pavement(crossing)
    # Clear the two walking layers across a rare, bounded plot. The building
    # shells replace this air; remaining courtyard/roads are genuinely open.
    a.fill(0,1,0,w-1,2,d-1,AIR)
    return a


def shell(a,x,z,w,d,floors,wall,floor='stone_bricks',roof='stone_bricks'):
    """One to three stories, full interior air, three-wide through doors."""
    assert 10<=w and 10<=d and 1<=floors<=3
    top=floors*4
    a.fill(x,1,z,x+w-1,top,z+d-1,AIR)
    a.fill(x,0,z,x+w-1,0,z+d-1,'stone_bricks')
    for f in range(floors):
        b=1+f*4
        for y in range(b,b+3):
            for xx in range(x,x+w):
                for zz in range(z,z+d):
                    if xx not in (x,x+w-1) and zz not in (z,z+d-1):
                        continue
                    corner=xx in (x,x+w-1) and zz in (z,z+d-1)
                    side=(xx-x if zz in (z,z+d-1) else zz-z)
                    if not corner and y==b+1 and side%4 in (1,2):
                        block='glass' if a.rng.random()>.35 else AIR
                    elif not corner and y>b and a.rng.random()<.045:
                        block=AIR
                    else:
                        block=wall if a.rng.random()>.10 else 'cracked_stone_bricks'
                    a.put(xx,y,zz,block)
        if f+1<floors:
            a.fill(x,b+3,z,x+w-1,b+3,z+d-1,floor)
    for xx in range(x,x+w):
        for zz in range(z,z+d):
            edge=xx in (x,x+w-1) or zz in (z,z+d-1)
            a.put(xx,top,zz,roof if edge or a.rng.random()>.065 else AIR)
    for xx in range(x+w//2-1,x+w//2+2):
        for yy in (1,2):
            a.put(xx,yy,z,AIR)
            a.put(xx,yy,z+d-1,AIR)
    # Straight stair runs in distinct lanes for each transition. The last stair
    # meets a solid landing at the next story; both levels have head clearance.
    for f in range(floors-1):
        start=x+2
        lane=z+2+f*4
        base=1+4*f
        for i in range(4):
            sx,sy=start+i,base+i
            for yy in range(base,sy):
                a.put(sx,yy,lane,'stone_bricks')
            a.put(sx,sy,lane,'stone_brick_stairs',
                  {'facing':'east','half':'bottom','shape':'straight','waterlogged':'false'})
            for yy in (sy+1,sy+2):
                a.put(sx,yy,lane,AIR)
        # Landing is at the top floor level, with room to turn at its side.
        a.put(start+4,base+3,lane,floor)
        a.put(start+4,base+4,lane,AIR)
        a.put(start+4,base+5,lane,AIR)


def partition(a,x0,x1,z,y,opening,wall):
    """Short interior wall, two walkable cells at the opening."""
    for x in range(x0,x1+1):
        if x in opening:
            continue
        for yy in (y,y+1):
            a.put(x,yy,z,wall)


def bed(a,x,y,z):
    # Block-built bed silhouette; no additional block entity or custom art.
    a.put(x,y,z,'white_wool')
    a.put(x+1,y,z,'light_blue_wool')
    a.put(x+2,y,z,'light_blue_wool')


def shelves(a,x,y,z,length,block='bookshelf'):
    for dz in range(length):
        a.put(x,y,z+dz,block)


def chest_pair(a,x,z,w,d,y,role,other=None):
    # Opposite corners, away from the stair lanes. Approaches face inward.
    a.chest(x+2,y,z+d-4,role,'east')
    a.chest(x+w-3,y,z+d-4,other or role,'west')


def housing(a,x,z,w,d,floors,wall):
    shell(a,x,z,w,d,floors,wall,'spruce_planks','stone_bricks')
    for f in range(floors):
        y=1+f*4
        # Two modest rooms on the far side of the open landing.
        partition(a,x+1,x+w-2,z+d-7,y,(x+w//2-1,x+w//2),'light_gray_concrete')
        bed(a,x+2,y,z+d-2)
        shelves(a,x+w-2,y,z+8,2)
        chest_pair(a,x,z,w,d,y,'apartment_cache','residential')
        a.put(x+w-3,y,z+3,'crafting_table')


def market(a,x,z,w,d):
    shell(a,x,z,w,d,2,'bricks','spruce_planks','stone_bricks')
    # Counter islands and shelving, always keep the main aisle open.
    for zz in (z+5,z+10):
        a.fill(x+w-5,1,zz,x+w-3,1,zz,'smooth_stone')
    shelves(a,x+1,1,z+7,4,'bookshelf')
    a.chest(x+3,1,z+d-4,'market_cache','east')
    a.chest(x+w-3,1,z+d-4,'market_cache','west')
    chest_pair(a,x,z,w,d,5,'market_cache','residential')


def garage(a,x,z,w,d):
    shell(a,x,z,w,d,1,'gray_concrete','stone_bricks','gray_concrete')
    for xx in range(x+w//2-3,x+w//2+4):
        for yy in (1,2,3):
            a.put(xx,yy,z,AIR)
    a.wreck(x+3,z+4)
    a.put(x+w-3,1,z+4,'furnace')
    a.put(x+w-4,1,z+4,'crafting_table')
    chest_pair(a,x,z,w,d,1,'workshop','market_cache')


def office(a,x,z,w,d):
    shell(a,x,z,w,d,2,'light_gray_concrete','smooth_stone','stone_bricks')
    for f in range(2):
        y=1+4*f
        partition(a,x+1,x+w-2,z+d-7,y,(x+w//2-1,x+w//2),'white_concrete')
        a.fill(x+w-5,y,z+6,x+w-3,y,z+6,'smooth_stone')
        shelves(a,x+1,y,z+8,2)
        chest_pair(a,x,z,w,d,y,'civic_cache','residential')


def city_avenue():
    a=urban_plot('city_avenue',46,46,14,381)
    # Four independently traversable original lots with wide streets between.
    housing(a,1,1,19,19,3,'bricks')
    market(a,26,1,19,19)
    garage(a,1,26,19,19)
    office(a,26,26,19,19)
    # Street furniture/wrecks stay out of the central intersection.
    a.wreck(21,5);a.wreck(21,34)
    for x,z in ((20,20),(25,20),(20,25),(25,25)):
        a.put(x,1,z,'cobblestone_wall')
    a.write()


def county_hospital():
    a=urban_plot('county_hospital',42,38,14,509,False)
    x,z,w,d=4,4,34,25
    shell(a,x,z,w,d,3,'white_concrete','smooth_stone','light_gray_concrete')
    mid=x+w//2
    # Clearly recognizable block-built medical marker over the main entry.
    for dx in (-1,0,1):a.put(mid+dx,3,z,'red_concrete')
    a.put(mid,4,z,'red_concrete')
    for f in range(3):
        y=1+4*f
        # Ward wings divided into bays. Central corridor and both stair lanes
        # remain open; wall openings give access to every bed/cache.
        for zz in (z+9,z+17):
            partition(a,x+1,mid-4,zz,y,(x+8,x+9),'light_gray_concrete')
            partition(a,mid+4,x+w-2,zz,y,(x+w-9,x+w-8),'light_gray_concrete')
        for zz in (z+12,z+20):
            bed(a,x+2,y,zz)
            bed(a,x+w-5,y,zz)
        a.fill(mid+5,y,z+4,mid+8,y,z+4,'smooth_stone')
        # Separate treatment storage and a general ward cache on each story.
        a.chest(x+3,y,z+d-3,'hospital_ward','east')
        a.chest(x+w-4,y,z+d-3,'hospital_ward','west')
        if f!=2:
            a.chest(x+w-3,y,z+6,'medical_storage','west')
        if f==0:
            a.chest(x+12,y,z+3,'clinic','east')
        if f==2:
            a.chest(x+w-3,y,z+6,'medical_storage','west')
    # Open ambulance bay with a small canopy and parked block-built wrecks.
    a.wreck(8,32);a.wreck(29,32)
    for xx in (16,25):
        for zz in (32,36):
            a.fill(xx,1,zz,xx,4,zz,'stone_bricks')
    a.fill(16,4,32,25,4,36,'light_gray_concrete')
    a.chest(18,1,34,'hospital_ward','east')
    a.write()


def distributed_base():
    a=urban_plot('relief_compound',44,38,10,603,False)
    mid=22
    # Perimeter is intentionally breached in several places; central entry
    # and back gate are wide open. No imported military map.
    for x in range(1,43):
        if x not in range(mid-2,mid+3):
            for z in (1,36):
                a.put(x,1,z,'stone_bricks')
                if (x+z)%8!=0:a.put(x,2,z,'iron_bars')
    for z in range(2,36):
        if z not in (18,19,20):
            for x in (1,42):
                a.put(x,1,z,'stone_bricks')
                if (x+z)%7!=0:a.put(x,2,z,'iron_bars')
    # Supply hall, barracks, repair shed and dispatch shelter.
    shell(a,3,4,16,12,1,'gray_concrete')
    shell(a,26,4,15,12,2,'light_gray_concrete','spruce_planks')
    shell(a,3,23,16,12,1,'gray_concrete')
    shell(a,26,23,15,12,1,'stone_bricks')
    chest_pair(a,3,4,16,12,1,'armory_cache','depot')
    a.chest(16,1,7,'armory_cache','west')
    for y in (1,5):
        chest_pair(a,26,4,15,12,y,'barracks_cache','barracks_cache')
        bed(a,29,y,14)
        bed(a,35,y,14)
    chest_pair(a,3,23,16,12,1,'workshop','depot')
    a.put(15,1,27,'furnace');a.put(16,1,27,'crafting_table')
    chest_pair(a,26,23,15,12,1,'armory_cache','depot')
    a.wreck(21,7);a.wreck(21,26)
    # Short open-sided covered loading platform, no trapped loot.
    for xx,zz in ((5,18),(16,18),(5,20),(16,20)):
        a.fill(xx,1,zz,xx,3,zz,'stone_bricks')
    a.fill(5,4,18,16,4,20,'gray_concrete')
    a.chest(8,1,19,'depot','east')
    a.write()


def main():
    city_avenue();county_hospital();distributed_base()
    # Distinct salts and conservative spacing/terrain acceptance. Each location
    # is one native jigsaw piece rather than an expensive runtime block loop.
    structure('city_avenue',38,16,4271105,[('city_avenue',1)],8,terrain_radius=3)
    structure('county_hospital',44,20,4271106,[('county_hospital',1)],8,terrain_radius=3)
    structure('relief_compound',52,24,4271107,[('relief_compound',1)],7,terrain_radius=3)

    loot('apartment_cache',[item('bread',10,1,3),item('apple',8,1,2),item('string',7,1,3),
        item('paper',6,1,3),item('leather',5,1,2),item('coal',6,1,3)],
        [item('iron_ingot',4,1,2),item('golden_apple',1),item('zombie_apocalypse:field_dressing',2)],rolls=(1,3),empty=27)
    loot('market_cache',[item('bread',11,1,3),item('baked_potato',9,1,3),item('cooked_beef',6,1,2),
        item('carrot',8,1,3),item('torch',5,1,4),item('string',5,1,2)],
        [item('zombie_apocalypse:field_dressing',4),item('arrow',4,2,4),item('emerald',2),item('zombie_apocalypse:scout_launcher',2)],rolls=(2,3),empty=30)
    loot('civic_cache',[item('paper',12,1,4),item('book',7,1,2),item('coal',6,1,3),
        item('bread',6,1,2),item('copper_ingot',5,1,3)],
        [item('emerald',3),item('iron_ingot',3),item('zombie_apocalypse:medicine_vials',2)],rolls=(1,3),empty=25)
    loot('hospital_ward',[item('zombie_apocalypse:medicine_vials',10,1,2),
        item('zombie_apocalypse:field_dressing',9,1,2),item('paper',7,1,3),
        item('string',6,1,2),item('glass_bottle',7,1,2),item('bread',5,1,2)],
        [item('zombie_apocalypse:antibiotics',3),item('zombie_apocalypse:medicine_vials_pure_water',5),item('golden_apple',1)],rolls=(1,3),empty=25)
    loot('medical_storage',[item('zombie_apocalypse:medicine_vials_pure_water',10,1,2),
        item('zombie_apocalypse:field_dressing',9,1,2),item('glass_bottle',7,1,3),
        item('zombie_apocalypse:blood_clot',4,1,2),item('paper',6,1,2)],
        [item('zombie_apocalypse:antibiotics',5),item('zombie_apocalypse:medicine_table',2),item('golden_apple',1)],rolls=(2,3),empty=26)
    loot('armory_cache',[item('zombie_apocalypse:rescue_bolt',10,2,6),item('arrow',8,3,7),
        item('iron_ingot',6,1,2),item('flint',7,1,3),item('leather',4,1,2),
        item('zombie_apocalypse:reinforced_bolt',5,1,4)],
        [item('zombie_apocalypse:field_launcher',3),item('zombie_apocalypse:patrol_blade',4),
         item('crossbow',3),item('chainmail_chestplate',2),item('shield',3),
         item('zombie_apocalypse:heavy_launcher',2),item('zombie_apocalypse:rescue_axe',3)],rolls=(2,3),empty=32)
    loot('barracks_cache',[item('bread',10,1,3),item('cooked_beef',7,1,2),item('leather',7,1,3),
        item('torch',7,1,4),item('zombie_apocalypse:field_dressing',5,1,2)],
        [item('iron_helmet',2),item('iron_ingot',3,1,2),item('zombie_apocalypse:rescue_bolt',3,2,4)],rolls=(1,3),empty=28)

if __name__=='__main__':
    main()
