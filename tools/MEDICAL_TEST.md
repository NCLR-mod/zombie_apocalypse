# Field first-aid and infection feedback (0.5.0)

Original balance revision: partial infected contacts appear as an amber HUD
counter before the fifth hit triggers the native three-minute infection
effect. The existing optional HUD payload remains the same shape: the
existing i32 value is positive seconds or negative partial hits; older
clients simply omit the new amber display. Overworld event status is still
hidden outside the Overworld while medical status is shown.

Craft two field dressings from paper, string and a prepared pure-water vial,
or find them occasionally in clinic loot. Main-hand use in survival/adventure
consumes exactly one via the inventory transaction, reduces the existing
partial-contact counter by two and checkpoints that update. A shared eight-tick
input delay prevents consuming two dressings when air/block interaction
callbacks overlap. No use at zero
risk or after full infection has begun, no free health restoration, no new
drawn textures. The native item/paper visual is reused.

The full infection still lasts three minutes; the last minute brings short
weakness, the last 30 seconds short slowness and up to two damage every five
seconds. Symptoms do not directly reduce health below one point; other
damage and the existing outbreak can still kill. Golden apples/antibiotics
retain their existing cure path. Existing native effects are not overwritten
or removed; symptoms expire naturally within 40 ticks of a cure. This avoids
the old nine-damage pulses killing the player long before the visible
countdown, or holding a random use item to bypass symptoms.

Device checks:
1. Take one through four melee hits from an infected. Verify amber risk
   1/5..4/5 and persistence on reload/dimension transition.
2. Craft the dressing, check display names/icon and stack count. Use it with
   four risk: expect 2/5, one consumed. Use again: no risk and one consumed.
   With zero risk, creative mode or active infection, no consumption.
3. Take the fifth hit; verify full countdown, weakness at one minute,
   slowness at 30 seconds, and bounded pulses even while holding use.
   Cure with each valid item; countdown and partial exposure clear and
   short symptoms expire. Independently applied potion effects are preserved.
4. Check old and newly generated clinic loot, inventory slot synchronization
   in air/on blocks, and world-data checkpoint behavior after closing/reopening.
5. Check NCLR 2.4.1 on mobile; no per-mob additional scan is made by this feature.

Daily stage and next-moon notices now use saved day high-water marks rather
than requiring the first 20 world ticks after sunrise. Test sleeping, entering
a world midday, and moving time backward; notices must not spam.
