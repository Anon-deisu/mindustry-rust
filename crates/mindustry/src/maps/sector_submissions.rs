// Source: core/src/mindustry/maps/SectorSubmissions.java
use crate::{
    content::{ContentRegistry, Planets},
    ctype::ContentType,
    type_::{Planet, Sector, SectorId, SectorPreset},
};
use std::{collections::HashMap, io, path::Path};

#[derive(Clone, Debug, Default)]
pub struct MapSubmission {
    pub author: String,
    pub thread_link: String,
    pub map_file_link: String,
}
#[derive(Clone, Debug)]
pub struct SectorSubmissions {
    pub thread_map: HashMap<SectorId, MapSubmission>,
}
impl Default for SectorSubmissions {
    fn default() -> Self {
        let mut result = Self {
            thread_map: HashMap::new(),
        };
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 0,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926780860698784"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 6,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926782966497322"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 13,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926785164312810"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 16,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926788280680579"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 19,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926792479183019"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 20,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926794114961634"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 24,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926797042581716"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 27,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926798833287289"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 30,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926800854945823"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 47,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926802591645820"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 55,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926823277695189"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 66,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926825941078128"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 67,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926828696866898"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 69,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926831326822610"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 76,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926833411391580"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 92,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926835621527615"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 94,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926838079393802"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 103,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926839559979030"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 111,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926842659569864"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 116,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926845058711734"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 127,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926869465632829"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 133,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926871227240770"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 138,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926873152164004"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 150,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926876457537547"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 157,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926879502598155"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 161,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926882203730024"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 162,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926884606808247"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 176,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926887203213353"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 180,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926889648619580"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 185,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926892181983283"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 191,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926912004001914"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 192,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926914122256449"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 197,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926916911599676"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 200,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926918429806755"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 204,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926921130807447"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 207,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926923370827827"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 225,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926925719376152"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 230,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926927585841163"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 237,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926929636851812"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 242,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926931923013843"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 243,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926955423694978"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 244,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926957738954762"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 245,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926971286290584"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 246,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926973454745600"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 247,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926976361533752"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 248,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379926979129774151"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 251,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379928042637361382"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 254,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379928045577703424"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 259,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379928048245280871"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 263,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379928050010951694"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result.thread_map.insert(
            SectorId {
                planet: Planets::SERPULO,
                id: 265,
            },
            MapSubmission {
                thread_link: "https://discord.com/channels/391020510269669376/1379928052921929891"
                    .into(),
                ..MapSubmission::default()
            },
        );
        result
    }
}
impl SectorSubmissions {
    pub fn get_sector_thread(&self, sector: &Sector) -> Option<&str> {
        if !sector.generate_enemy_base {
            return None;
        }
        self.thread_map.get(&sector.key).map(|submission| {
            if submission.map_file_link.is_empty() {
                submission.thread_link.as_str()
            } else {
                submission.map_file_link.as_str()
            }
        })
    }
    pub fn register_sectors(
        &mut self,
        registry: &mut ContentRegistry,
        planets: &mut [Planet],
        all: &mut Vec<SectorPreset>,
        assets: Option<&Path>,
        build: i32,
        bundle: Option<&crate::ui::Bundle>,
    ) -> io::Result<()> {
        self.register_sector(76,"Tyrant-classZzz","https://discord.com/channels/391020510269669376/1379926833411391580/1479890094486716499",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(47,"tinport","https://discord.com/channels/391020510269669376/1379926802591645820/1481778410018570274",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(225,"Summi","https://discord.com/channels/391020510269669376/1379926925719376152/1419026814826709103",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(111,"enwyz","https://discord.com/channels/391020510269669376/1379926842659569864/1523343841472675853",-1,10.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(176,"wpx","https://discord.com/channels/391020510269669376/1379926887203213353/1419025548696621209",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(13,"chocomint","https://discord.com/channels/391020510269669376/1379926785164312810/1518092246300229677",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(259,"tinport","https://discord.com/channels/391020510269669376/1379928048245280871/1381300770866987049",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(192,"Skeledragon","https://discord.com/channels/391020510269669376/1379926914122256449/1380767793989029923",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(127,"playfree","https://discord.com/channels/391020510269669376/1379926869465632829/1380253194428354602",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(207,"cyan","https://discord.com/channels/391020510269669376/1379926923370827827/1405919087883976837",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(94,"Wine","https://discord.com/channels/391020510269669376/1379926838079393802/1433736458174468197",-1,5.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(16,"Namero","https://discord.com/channels/391020510269669376/1379926788280680579/1409970152283312352",-1,5.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(116,"Jamespire","https://discord.com/channels/391020510269669376/1379926845058711734/1483297088426082336",-1,5.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(69,"Oct","https://discord.com/channels/391020510269669376/1379926831326822610/1406230980120940556",-1,5.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(92,"Locla^Glass","https://discord.com/channels/391020510269669376/1379926835621527615/1525448711646482486",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(197,"Hengryton Luck","https://discord.com/channels/391020510269669376/1379926916911599676/1423257237341863966",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(67,"-RosaliaGream-","https://discord.com/channels/391020510269669376/1379926828696866898/1523254871187521589",-1,10.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(180,"Locla^Glass","https://discord.com/channels/391020510269669376/1379926889648619580/1426523800815538178",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(55,"Amomogus391","https://discord.com/channels/391020510269669376/1379926823277695189/1478733623829200910",-1,10.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(19,"Hengryton Luck","https://discord.com/channels/391020510269669376/1379926792479183019/1424375936169545730",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(200,"Axye","https://discord.com/channels/391020510269669376/1379926918429806755/1419180347232485448",-1,3.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(191,"tinport","https://discord.com/channels/391020510269669376/1379926912004001914/1421139764819660884",-1,10.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(6,"Locla^Glass","https://discord.com/channels/391020510269669376/1506531529847869590/1522968348575400129",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(265,"Dem0","https://discord.com/channels/391020510269669376/1379928052921929891/1450757980206137359",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(161,"Hengryton Luck","https://discord.com/channels/391020510269669376/1379926882203730024/1416686287204782217",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(24,"Stormrider","https://discord.com/channels/391020510269669376/1379926797042581716/1419213541512187935",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(263,"Locla^Glass","https://discord.com/channels/391020510269669376/1506531529847869590/1522968537256300677",-1,10.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(66,"quad","https://discord.com/channels/391020510269669376/1379926825941078128/1419165493008535706",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(248,"iqtik123","https://discord.com/channels/391020510269669376/1379926979129774151/1417864622412922890",-1,5.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(133,"wpx","https://discord.com/channels/391020510269669376/1379926871227240770/1419018550932279440",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(185,"quad","https://discord.com/channels/391020510269669376/1379926892181983283/1419231958336016458",-1,5.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(254,"wpx","https://discord.com/channels/391020510269669376/1379928045577703424/1420456601667502193",-1,10.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(0,"iqtik123","https://discord.com/channels/391020510269669376/1379926780860698784/1482671494268977341",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(30,"cyan","https://discord.com/channels/391020510269669376/1379926800854945823/1423932799647481910",-1,10.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(20,"Namero","https://discord.com/channels/391020510269669376/1379926794114961634/1406768731471872162",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(162,"Bravo Tizmo","https://discord.com/channels/391020510269669376/1379926884606808247/1443239231366500415",-1,10.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(230,"Jamespire","https://discord.com/channels/391020510269669376/1379926927585841163/1483113630202335447",-1,5.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(240,"hhhi17","https://discord.com/channels/391020510269669376/1253758616117186590/1253758616117186590",-1,8.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(202,"D&X","https://discord.com/channels/391020510269669376/1253760205091635201/1253760205091635201",33,5.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(246,"enwyz","https://discord.com/channels/391020510269669376/1379926839559979030/1429203869514207255",-1,10.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(244,"Chocomint","https://discord.com/channels/391020510269669376/1379926929636851812/1474447354982563840",-1,10.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(242,"cyan","https://discord.com/channels/391020510269669376/1379926873152164004/1470268689201889464",-1,10.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(243,"Jamespire","https://discord.com/channels/391020510269669376/1379926876457537547/1484013941477609543",-1,10.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(247,"Locla^Glass","https://discord.com/channels/391020510269669376/1379926976361533752/1431827990295220266",-1,10.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(245,"Grushashusha","https://discord.com/channels/391020510269669376/1379926971286290584/1523071426033221733",-1,10.0,registry,planets,all,assets,build,bundle)?;
        self.register_sector(27,"Stormrider","https://discord.com/channels/391020510269669376/1379926798833287289/1451252137224044722",-1,13.0,registry,planets,all,assets,build,bundle)?;
        let special = planets[Planets::SERPULO as usize].sectors[27].borrow()
            .preset
            .unwrap();
        all[special as usize].show_hidden = true;
        all[special as usize]
            .shield_sectors
            .extend([246, 244, 242].map(|id| SectorId {
                planet: Planets::SERPULO,
                id,
            }));
        for (name, position, capture, difficulty) in [
            ("fallenVessel", -1, 70, 8.0),
            ("geothermalStronghold", 264, 0, 10.0),
            ("cruxscape", 54, 0, 10.0),
        ] {
            let id = registry
                .register(ContentType::Sector, name)
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, name, None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, position, false, assets, build)?;
            preset.require_unlock = false;
            preset.capture_wave = capture;
            preset.difficulty = difficulty;
            all.push(preset);
        }
        Ok(())
    }
    fn register_sector(
        &mut self,
        position: i32,
        author: &str,
        link: &str,
        capture: i32,
        difficulty: f32,
        registry: &mut ContentRegistry,
        planets: &mut [Planet],
        all: &mut Vec<SectorPreset>,
        assets: Option<&Path>,
        build: i32,
        bundle: Option<&crate::ui::Bundle>,
    ) -> io::Result<()> {
        let key = SectorId {
            planet: Planets::SERPULO,
            id: position,
        };
        let submission = self.thread_map.entry(key).or_default();
        submission.author = author.into();
        submission.map_file_link = link.into();
        let name = format!("sector-serpulo-{position}");
        let id = registry
            .register(ContentType::Sector, &name)
            .map_err(io::Error::other)?;
        let mut preset = SectorPreset::new(id, name, Some(format!("hidden/{position}")));
        if let Some(bundle) = bundle {
            preset.load_services(bundle, None);
        }
        preset.initialize(planets, Planets::SERPULO, position, false, assets, build)?;
        if preset.credit.is_none() {
            preset.credit = Some(author.into());
        }
        preset.require_unlock = false;
        if difficulty > 0.0 {
            preset.difficulty = difficulty;
        }
        if capture > 0 {
            preset.capture_wave = capture;
        } else {
            planets[Planets::SERPULO as usize].sectors[position as usize].borrow_mut().generate_enemy_base =
                true;
        }
        all.push(preset);
        Ok(())
    }
}
