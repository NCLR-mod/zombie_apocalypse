use super::*;

#[test]
fn spawn_gates_and_drop_names_are_namespace_aware() {
    for (short, day) in [("zombie_001",2), ("zombie_002",2), ("zombie_003",21), ("zombie_004",41), ("zombie_worms",2)] {
        let kind = format!("zombie_apocalypse:{short}");
        assert_eq!(short_kind(&kind),short);
        assert!(is_custom_kind(&kind));
        assert_eq!(first_spawn_day(&kind),Some(day));
    }
    for other in ["other:zombie_001","minecraft:blaze","minecraft:skeleton","minecraft:creeper"] {
        assert_eq!(first_spawn_day(other),None);
        assert!(!is_custom_kind(other));
    }
    assert_eq!(first_spawn_day("minecraft:zombie"),Some(2));
}

#[test]
fn fifth_hit_queues_exactly_one_infection_and_cure_resets_hits() {
    let mut rt = Runtime::new();
    for _ in 0..4 { rt.record_hit(1); }
    rt.record_hit(2);
    assert!(rt.pending_infect.is_empty());
    rt.record_hit(1);
    rt.record_hit(1);
    assert_eq!(rt.pending_infect,HashSet::from([1]));
    rt.pending_infect.remove(&1);
    rt.infected.insert(1);
    for _ in 0..6 { rt.record_hit(1); }
    assert!(rt.pending_infect.is_empty());
    rt.clear_infection(1);
    assert_eq!(rt.infection_hits.get(&2),Some(&1));
    for _ in 0..5 { rt.record_hit(1); }
    assert!(rt.pending_infect.contains(&1));
}

#[test]
fn animation_duration_uses_ticks() {
    let r = CustomMobRenderer(CustomMob::Zombie001);
    CLIENT_SWINGS.lock().unwrap().insert(101);
    assert_eq!(r.attack_elapsed(101,50.0),Some(0.0));
    assert_eq!(r.attack_elapsed(101,58.0),Some(8.0));
    assert_eq!(r.attack_elapsed(101,60.0),None);
}

#[test]
fn models_bake_all_required_animations() {
    let mut count = 0;
    for m in [CustomMob::Zombie001, CustomMob::Zombie002, CustomMob::Zombie003, CustomMob::Zombie004, CustomMob::Worms] {
        let assets = CustomMobRenderer(m).assets();
        for name in ["WALK","STILL","ATTACK"] { assert!(assets.anim(name).is_some()); }
        count += assets.anims.len();
    }
    assert_eq!(count,18);
}

#[test]
fn health_changes_keep_damage_and_do_not_revive() {
    assert_eq!(scaled_health(5.0,20.0,40.0),10.0);
    assert_eq!(scaled_health(0.0,20.0,40.0),0.0);
    assert_eq!(scaled_health(12.0,40.0,20.0),6.0);
}

#[test]
fn day_and_stage_boundaries() {
    assert_eq!(day_from_time(23999),1);
    assert_eq!(day_from_time(24000),2);
    assert_eq!(stage_for_day(30),3);
    assert_eq!(stage_for_day(31),4);
    assert_eq!(stage_for_day(51),6);
    assert_eq!(stage_for_day(1000),10);
}

#[test]
fn variants_preserve_base_stats_and_apply_stage_before_moon() {
    assert_eq!(zombie_stats("zombie_apocalypse:zombie_001",1,false,None), (30.0,4.0,0.1));
    assert_eq!(zombie_stats("zombie_apocalypse:zombie_004",1,false,None), (80.0,6.0,0.5));
    assert_eq!(zombie_stats("zombie_apocalypse:zombie_002",5,true,Some(Moon::Blood)).0,105.0);
}
