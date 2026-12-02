// Source: core/src/mindustry/audio/SoundPriority.java
pub trait SoundPriorityBackend {
    fn set_ui_bus(&mut self, name: &str);
    fn set_priority(&mut self, name: &str, priority: f32);
    fn set_max_concurrent(&mut self, name: &str, max: i32);
    fn set_concurrent_group(&mut self, name: &str, group: i32);
    fn set_min_concurrent_interrupt_fraction_all(&mut self, first: f32, second: f32);
    fn set_min_concurrent_interrupt(&mut self, name: &str, value: f32);
    fn set_falloff_offset(&mut self, name: &str, value: f32);
}

#[derive(Debug)]
pub struct SoundPriority {
    last_group: i32,
}

impl Default for SoundPriority {
    fn default() -> Self {
        Self { last_group: 1 }
    }
}

impl SoundPriority {
    pub fn init(&mut self, audio: &mut impl SoundPriorityBackend) {
        audio.set_ui_bus("coreLaunch");
        for sound in ["beamPlasma", "shootMeltdown", "beamMeltdown"] {
            audio.set_max_concurrent(sound, 7);
        }
        Self::set(
            audio,
            3.0,
            &[
                "acceleratorLaunch",
                "acceleratorCharge",
                "coreLand",
                "coreLaunch",
            ],
        );
        Self::set(
            audio,
            2.0,
            &[
                "beamMeltdown",
                "beamLustre",
                "beamPlasma",
                "explosionReactor",
                "explosionReactor2",
                "explosionReactorNeoplasm",
                "explosionCore",
                "blockExplodeElectricBig",
                "blockExplodeExplosive",
                "blockExplodeExplosiveAlt",
            ],
        );
        Self::set(
            audio,
            1.5,
            &[
                "shootMeltdown",
                "shootSublimate",
                "shootForeshadow",
                "shootConquer",
                "shootCorvus",
                "chargeCorvus",
                "chargeVela",
                "chargeLancer",
                "shootReign",
                "shootEclipse",
                "shootArtillerySapBig",
                "shootToxopidShotgun",
                "beamPlasmaSmall",
                "shootNavanax",
                "explosionNavanax",
            ],
        );
        Self::set(
            audio,
            1.0,
            &[
                "loopConveyor",
                "loopSmelter",
                "loopDrill",
                "loopExtract",
                "loopFlux",
                "loopHum",
                "loopBio",
                "loopTech",
                "loopUnitBuilding",
            ],
        );
        audio.set_max_concurrent("shootLancer", 5);
        self.same_group(audio, &["shootFlame", "shootFlamePlasma"]);
        self.same_group(
            audio,
            &[
                "shootMissile",
                "shootMissileShort",
                "shootMissilePlasmaShort",
            ],
        );
        self.same_group(audio, &["shootArc", "shootPulsar"]);
        audio.set_min_concurrent_interrupt_fraction_all(0.25, 0.5);
        for (sound, value) in [
            ("mechStepSmall", 0.5),
            ("mechStep", 0.5),
            ("walkerStep", 0.6),
            ("mechStepHeavy", 0.6),
        ] {
            audio.set_min_concurrent_interrupt(sound, value);
        }
        audio.set_max_concurrent("shieldHit", 4);
        for sound in [
            "mechStep",
            "mechStepHeavy",
            "walkerStep",
            "walkerStepSmall",
            "walkerStepTiny",
        ] {
            audio.set_max_concurrent(sound, 5);
        }
        Self::set(audio, -1.0, &["blockHeal", "healWave"]);
        Self::set(
            audio,
            -2.0,
            &[
                "mechStep",
                "mechStepHeavy",
                "walkerStep",
                "walkerStepSmall",
                "walkerStepTiny",
                "mechStepSmall",
            ],
        );
        audio.set_falloff_offset("explosionCore", 100.0);
        audio.set_falloff_offset("blockExplodeElectricBig", 70.0);
    }

    fn set(audio: &mut impl SoundPriorityBackend, value: f32, sounds: &[&str]) {
        for sound in sounds {
            audio.set_priority(sound, value);
        }
    }

    fn same_group(&mut self, audio: &mut impl SoundPriorityBackend, sounds: &[&str]) {
        let group = self.last_group;
        self.last_group += 1;
        for sound in sounds {
            audio.set_concurrent_group(sound, group);
        }
    }
}
