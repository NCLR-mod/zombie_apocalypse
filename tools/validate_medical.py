"""Validate native-texture first-aid item, recipe, translations and clinic loot."""
import json
from pathlib import Path
root=Path(__file__).resolve().parents[1]
ns="zombie_apocalypse"
data=root/"data"/ns
assets=root/"assets"/ns
read=lambda p:json.loads(p.read_text(encoding="utf-8"))
item=read(data/"horizon/item/field_dressing.json")
assert item=={"template":"minecraft:paper","max_stack_size":16}
model=read(assets/"items/field_dressing.json")["model"]["model"]
assert model==ns+":item/field_dressing"
assert read(assets/"models/item/field_dressing.json")["textures"]["layer0"]=="minecraft:item/paper"
r=read(data/"recipe/field_dressing.json")
assert r["type"]=="minecraft:crafting_shaped"
assert all(len(row)==2 for row in r["pattern"])
assert set("".join(r["pattern"]))-{" "}==set(r["key"])
assert r["key"]["W"]["item"]==ns+":medicine_vials_pure_water"
assert (data/"horizon/item/medicine_vials_pure_water.json").exists()
assert r["result"]=={"id":ns+":field_dressing","count":2}
for lang in ["zh_cn","en_us","th_th"]:
 assert read(assets/"lang"/(lang+".json"))["item."+ns+".field_dressing"]
clinic=read(data/"loot_table/chests/clinic.json")
assert any(e.get("name")==ns+":field_dressing" for p in clinic["pools"] for e in p["entries"])
print("Field dressing recipe, native visual, translations and clinic loot verified")
