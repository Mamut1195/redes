//! The families the code branches on, by name (F15-04, D55). The registry is data
//! (`data/familias.json`, D52); this table is the only place in the code where a family key is
//! written, so a key is never compared as a loose string and a renamed key breaks one row, not
//! forty `match` arms. `tests/family_keys.rs` fails on a family key written anywhere else, and a
//! test here keeps the table equal to the registry.

/// A family of the registry, by its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Manhole,
    SewerPipe,
    WaterPipe,
    Outfall,
    Valve,
    Cock,
    WaterTank,
    Meter,
    SewerConnection,
    Chamber,
    StormInlet,
    Channel,
    InvertedSiphon,
    Catchment,
    TreatmentPlant,
    SewerPumping,
    Fitting,
    Cover,
    Ladder,
    Hydrant,
    MeterBox,
    InspectionBox,
    GritTrap,
    GreaseTrap,
    ReceivingBody,
    ThrustBlock,
    WaterConnection,
    Crossing,
    Benchmark,
    Intake,
    ConductionChamber,
    RapidMix,
    Flocculator,
    WaterSettler,
    Filter,
    Disinfection,
    WaterPumping,
    GritChamber,
    Screen,
    Gate,
    FlowGauge,
    DryingBed,
    Shed,
    SewageSettler,
    Reactor,
    Lagoon,
    TricklingFilter,
}

/// Every family and its key, in the order of the enum (a test keeps it so).
const KEYS: [(Family, &str); 47] = [
    (Family::Manhole, "saneamiento.pozo"),
    (Family::SewerPipe, "saneamiento.tuberia"),
    (Family::WaterPipe, "agua.tuberia"),
    (Family::Outfall, "saneamiento.descarga"),
    (Family::Valve, "agua.valvula"),
    (Family::Cock, "agua.llave"),
    (Family::WaterTank, "agua.tanque"),
    (Family::Meter, "agua.medidor"),
    (Family::SewerConnection, "saneamiento.acometida"),
    (Family::Chamber, "saneamiento.camara"),
    (Family::StormInlet, "saneamiento.sumidero"),
    (Family::Channel, "saneamiento.canal"),
    (Family::InvertedSiphon, "saneamiento.sifon"),
    (Family::Catchment, "agua.captacion"),
    (Family::TreatmentPlant, "agua.planta"),
    (Family::SewerPumping, "saneamiento.bombeo"),
    (Family::Fitting, "comun.accesorio"),
    (Family::Cover, "comun.tapa"),
    (Family::Ladder, "comun.escalera"),
    (Family::Hydrant, "agua.hidrante"),
    (Family::MeterBox, "agua.arqueta"),
    (Family::InspectionBox, "saneamiento.caja"),
    (Family::GritTrap, "saneamiento.arenero"),
    (Family::GreaseTrap, "saneamiento.trampa_grasa"),
    (Family::ReceivingBody, "comun.cuerpo_receptor"),
    (Family::ThrustBlock, "agua.dado_anclaje"),
    (Family::WaterConnection, "agua.acometida"),
    (Family::Crossing, "comun.cruce"),
    (Family::Benchmark, "comun.hito"),
    (Family::Intake, "agua.bocatoma"),
    (Family::ConductionChamber, "agua.camara"),
    (Family::RapidMix, "agua.mezcla"),
    (Family::Flocculator, "agua.floculador"),
    (Family::WaterSettler, "agua.sedimentador"),
    (Family::Filter, "agua.filtro"),
    (Family::Disinfection, "agua.desinfeccion"),
    (Family::WaterPumping, "agua.bombeo"),
    (Family::GritChamber, "comun.desarenador"),
    (Family::Screen, "comun.reja"),
    (Family::Gate, "comun.compuerta"),
    (Family::FlowGauge, "comun.aforador"),
    (Family::DryingBed, "comun.lecho_secado"),
    (Family::Shed, "comun.caseta"),
    (Family::SewageSettler, "saneamiento.sedimentador"),
    (Family::Reactor, "saneamiento.reactor"),
    (Family::Lagoon, "saneamiento.laguna"),
    (Family::TricklingFilter, "saneamiento.filtro_percolador"),
];

impl Family {
    /// The family whose key this is; `None` for a key the table does not know.
    pub fn of(key: &str) -> Option<Family> {
        KEYS.iter()
            .find(|(_, k)| *k == key)
            .map(|(family, _)| *family)
    }

    /// The family's key in the registry and in the project files.
    pub const fn key(self) -> &'static str {
        KEYS[self as usize].1
    }

    /// Whether `key` names this family.
    pub fn is(self, key: &str) -> bool {
        self.key() == key
    }

    /// Every family, in the order of the table.
    pub fn all() -> impl Iterator<Item = Family> {
        KEYS.iter().map(|(family, _)| *family)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn the_table_follows_the_order_of_the_enum() {
        for (i, (family, _)) in KEYS.iter().enumerate() {
            assert_eq!(*family as usize, i, "{family:?} out of place");
        }
    }

    #[test]
    fn the_table_names_every_family_of_the_registry_once() {
        let table: BTreeSet<&str> = KEYS.iter().map(|(_, k)| *k).collect();
        let registry: BTreeSet<&str> = crate::families::families().iter().map(|f| f.key).collect();
        assert_eq!(table.len(), KEYS.len(), "a key is repeated");
        assert_eq!(table, registry);
    }

    #[test]
    fn a_key_reads_back_as_its_family() {
        for family in Family::all() {
            assert_eq!(Family::of(family.key()), Some(family));
            assert!(family.is(family.key()));
        }
        assert_eq!(Family::of("saneamiento"), None);
        assert!(!Family::Manhole.is("saneamiento.tuberia"));
    }
}
