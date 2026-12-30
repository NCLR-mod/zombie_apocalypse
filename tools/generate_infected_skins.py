#!/usr/bin/env python3
"""Generate original 64x64 six-box infected clothes/face textures.
No external skins, models, or textures are used. Deterministic by role/index.
"""
from pathlib import Path
from PIL import Image, ImageDraw
import random

ROOT=Path(__file__).resolve().parents[1]/"assets/zombie_apocalypse/textures"
# Everyday wear, workwear, sportswear, security, protective workwear.
ROLES=[
 ("zombie_worms",[(81,105,111),(119,106,84),(96,79,96)],[(54,60,67),(61,75,81),(63,65,55)]),
 ("zombie001",[(123,106,74),(91,115,84),(110,93,79)],[(53,61,72),(60,65,60),(72,66,57)]),
 ("zombie002",[(83,115,135),(135,85,64),(79,123,106)],[(47,54,59),(60,59,63),(54,62,66)]),
 ("zombie003",[(65,82,104),(77,93,112),(70,86,88)],[(48,57,69),(44,54,64),(47,57,58)]),
 ("zombie004",[(91,103,76),(123,109,77),(85,99,105)],[(57,64,48),(76,69,55),(55,64,65)]),
]
SKINS=[(150,151,133),(123,135,117),(175,163,138),(130,119,107),(155,164,143)]
HAIRS=[(56,50,42),(79,67,53),(48,53,47),(102,89,67),(68,62,54)]
PARTS=[("head",0,0,8,8,8),("torso",16,16,8,12,4),("right_arm",40,16,4,12,4),
       ("left_arm",32,48,4,12,4),("right_leg",0,16,4,12,4),("left_leg",16,48,4,12,4)]

def shade(c,delta): return tuple(max(0,min(255,v+delta)) for v in c)
def face_boxes(u,v,w,h,d):
    # The SDK's cube net: top/bottom, west/front/east/back.
    return {"top":(u+d,v,w,d),"bottom":(u+d+w,v,w,d),
            "west":(u,v+d,d,h),"front":(u+d,v+d,w,h),
            "east":(u+d+w,v+d,d,h),"back":(u+d+w+d,v+d,w,h)}

def make_skin(role,idx):
    stem,shirts,pants=ROLES[role]
    rng=random.Random(7821+role*971+idx*337)
    skin=SKINS[(role*3+idx)%len(SKINS)]
    hair=HAIRS[(role+idx*2)%len(HAIRS)]
    shirt,leg=shirts[idx],pants[idx]
    boot=shade(leg,-26)
    im=Image.new("RGBA",(64,64))
    for part,u,v,w,h,d in PARTS:
        for face,(x,y,fw,fh) in face_boxes(u,v,w,h,d).items():
            panel=Image.new("RGBA",(fw,fh))
            p=panel.load(); draw=ImageDraw.Draw(panel)
            top=face in ("top","bottom")
            for py in range(fh):
                for px in range(fw):
                    if part=="head":
                        base=hair if face=="top" or (not top and py<(2 if face=="front" else 4)) else skin
                        if face=="bottom": base=skin
                        if not top and face in ("west","east","back") and py==3 and px in (0,fw-1): base=hair
                    elif part=="torso":
                        base=shirt
                        if role in (3,4) and not top and 2<=py<=8: base=shade(shirt,-19 if role==3 else -10)
                        if not top and py==11: base=shade(shirt,-20)
                    elif part.endswith("arm"):
                        sleeve= (4,9,3,9,10)[role]
                        base=shirt if face=="top" or (not top and py<sleeve) else skin
                        if face=="bottom": base=skin
                        if role>=3 and not top and py>=10: base=boot
                    else:
                        base=boot if face=="bottom" or (not top and py>=10) else leg
                    bias={"front":2,"back":-3,"west":-8,"east":-5,"top":8,"bottom":-10}[face]
                    p[px,py]=(*shade(base,bias+rng.choice([-5,-2,0,1,4])),255)
            if face=="front" and part=="head":
                # Restrained facial features: tired eyes, gray-green uneven skin, no gore.
                draw.line((1,3,2,3), fill=(*shade(skin,-46),255))
                draw.line((5,3,6,3), fill=(*shade(skin,-46),255))
                draw.point((2,3),fill=(185,186,166,255)); draw.point((5,3),fill=(185,186,166,255))
                draw.point((3,4), fill=(*shade(skin,-12),255))
                draw.line((3,6,4,6),fill=(*shade(skin,-55),255))
                draw.point((0,5),fill=(*shade(skin,-17),255)); draw.point((6,5),fill=(*shade(skin,-14),255))
                if idx==1: draw.line((1,5,2,5),fill=(*shade(skin,-15),255))
                if role==4:  # canvas cap painted around the top, not an enlarged head
                    draw.rectangle((0,0,7,1),fill=(*shade(shirt,-14),255))
            if face=="front" and part=="torso":
                dark=shade(shirt,-24); light=shade(shirt,19)
                draw.line((2,0,3,2,5,0),fill=(*dark,255))
                if role==0:
                    draw.line((4,2,4,10), fill=(*dark,255))
                    for yy in (3,6,9): draw.point((4,yy),fill=(*light,255))
                if role==1:
                    draw.rectangle((1,4,2,6),fill=(*dark,255))
                    draw.rectangle((5,4,6,6),fill=(*dark,255))
                    draw.point((6,3),fill=(177,167,127,255))
                    draw.line((1,8,6,8),fill=(*shade(shirt,23),255))
                if role==2:
                    draw.line((1,1,1,9),fill=(*light,255)); draw.line((6,1,6,9),fill=(*light,255))
                    draw.rectangle((3,3,4,4),fill=(*light,255))
                if role in (3,4):
                    draw.rectangle((1,3,6,8),fill=(*shade(shirt,-27),255))
                    for xx in (1,4): draw.rectangle((xx,5,xx+1,7),fill=(*dark,255))
                    draw.point((6,3),fill=(166,166,138,255))
                    if role==4: draw.line((1,9,6,9),fill=(*light,255))
            if not top and part.endswith("leg") and rng.randrange(4)==0:
                # Small cloth wear, not exposed bones.
                draw.point((rng.randrange(fw),rng.randrange(4,9)),fill=(*shade(leg,17),255))
            im.paste(panel,(x,y))
    name=stem+(f"_{idx}" if idx else "")
    dest=ROOT/"entity"/f"{name}.png"
    im.save(dest)
    return im

def egg(stem,shirt,leg):
    names={"zombie_worms":"zombie_worms","zombie001":"zombie_001","zombie002":"zombie_002","zombie003":"zombie_003","zombie004":"zombie_004"}
    im=Image.new("RGBA",(16,16)); p=im.load()
    for y in range(2,15):
        for x in range(2,14):
            q=((x-7.5)/(3.7+0.13*y))**2+((y-8.5)/6.4)**2
            if q<=1:
                c=shade(shirt,-25 if q>0.77 else (9 if x+y<12 else 0))
                if (x*11+y*7)%19<4 and q<0.77: c=leg
                p[x,y]=(*c,255)
    im.save(ROOT/"item"/f"{names[stem]}_spawn_egg.png")

if __name__=="__main__":
    for role,(stem,shirts,pants) in enumerate(ROLES):
        for idx in range(3): make_skin(role,idx)
        egg(stem,shirts[0],pants[0])
    print("Generated 15 original human infected skins and 5 matching icons.")
