pub mod api;
pub mod download;

pub use api::fetch_versions;
pub use download::{
    download_core_version, download_core_version_to_file, download_default_core_version,
    is_java_installed, open_url_in_browser, suggested_jar_filename, InstalledCoreResult,
};

const PAPER_LOGO_PNG: &[u8] = include_bytes!("../../assets/cores/paper.png");
const PURPUR_LOGO_PNG: &[u8] = include_bytes!("../../assets/cores/purpur.png");
const FOLIA_LOGO_PNG: &[u8] = include_bytes!("../../assets/cores/folia.png");
const LEAF_LOGO_PNG: &[u8] = include_bytes!("../../assets/cores/leaf.png");
const CANVAS_LOGO_PNG: &[u8] = include_bytes!("../../assets/cores/canvas.png");
const PUFFERFISH_LOGO_PNG: &[u8] = include_bytes!("../../assets/cores/pufferfish.png");
const DIVINEMC_LOGO_PNG: &[u8] = include_bytes!("../../assets/cores/divinemc.png");
const PUMPKIN_LOGO_PNG: &[u8] = include_bytes!("../../assets/cores/pumpkin.png");
const MINESTOM_LOGO_PNG: &[u8] = include_bytes!("../../assets/cores/minestom.png");
const FABRIC_LOGO_PNG: &[u8] = include_bytes!("../../assets/cores/fabric.png");
const QUILT_LOGO_PNG: &[u8] = include_bytes!("../../assets/cores/quilt.png");
const FORGE_LOGO_PNG: &[u8] = include_bytes!("../../assets/cores/forge.png");
const NEOFORGE_LOGO_PNG: &[u8] = include_bytes!("../../assets/cores/neoforge.png");
const VELOCITY_LOGO_PNG: &[u8] = include_bytes!("../../assets/cores/velocity.png");
const BUNGEECORD_LOGO_PNG: &[u8] = include_bytes!("../../assets/cores/bungeecord.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoreKind {
    Vanilla,
    Paper,
    Purpur,
    Folia,
    Leaf,
    CanvasMC,
    Pufferfish,
    Patina,
    DivineMC,
    PumpkinMC,
    Minestom,
    Fabric,
    Quilt,
    Forge,
    NeoForge,
    Mohist,
    Arclight,
    Velocity,
    BungeeCord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreBadge {
    Official,
    Framework,
}

#[derive(Debug, Clone, Copy)]
pub struct CoreCatalogEntry {
    pub kind: CoreKind,
    pub name: &'static str,
    pub version_range: &'static str,
    pub is_vanilla: bool,
    pub is_modded: bool,
    pub is_proxy: bool,
    pub badge: Option<CoreBadge>,
    pub description: &'static str,
    pub source_url: &'static str,
    pub logo_png: Option<&'static [u8]>,
}

#[derive(Debug, Clone)]
pub struct CoreVersionEntry {
    pub display: String,
    pub version: String,
    pub download_hint: String,
}

pub const CORE_CATALOG: &[CoreCatalogEntry] = &[
    CoreCatalogEntry {
        kind: CoreKind::Vanilla,
        name: "Vanilla",
        version_range: "1.2.5 - 26.3",
        is_vanilla: true,
        is_modded: false,
        is_proxy: false,
        badge: Some(CoreBadge::Official),
        description: "Это официальное серверное ядро от разработчиков игры (Mojang Studios), представляющее собой оригинальный, «чистый» Minecraft без каких-либо сторонних модификаций. Оно полностью сохраняет стандартные игровые механики, физику и поведение мобов такими же, как в одиночной игре, поэтому отлично подходит для технических серверов со сложными фермами, редстоун-механизмами и спидранов.",
        source_url: "https://www.minecraft.net/en-us/download/server",
        logo_png: None,
    },
    CoreCatalogEntry {
        kind: CoreKind::Paper,
        name: "Paper",
        version_range: "1.8.8 - 26.3",
        is_vanilla: true,
        is_modded: false,
        is_proxy: false,
        badge: None,
        description: "Высокопроизводительный форк Spigot с глубокими оптимизациями тиков, асинхронной загрузкой чанков и защитой от эксплойтов. Поддерживает тысячи Bukkit/Spigot/Paper плагинов и является стандартом для большинства современных серверов выживания и мини-игр.",
        source_url: "https://papermc.io/downloads/paper",
        logo_png: Some(PAPER_LOGO_PNG),
    },
    CoreCatalogEntry {
        kind: CoreKind::Purpur,
        name: "Purpur",
        version_range: "1.14.1 - 26.3",
        is_vanilla: true,
        is_modded: false,
        is_proxy: false,
        badge: None,
        description: "Расширенный форк Paper и Pufferfish, ориентированный на максимальную гибкость и тонкую настройку геймплея. Добавляет сотни дополнительных опций в purpur.yml, сохраняя высокую производительность и полную совместимость с плагинами Paper.",
        source_url: "https://purpurmc.org/downloads",
        logo_png: Some(PURPUR_LOGO_PNG),
    },
    CoreCatalogEntry {
        kind: CoreKind::Folia,
        name: "Folia",
        version_range: "1.19.4 - 26.3",
        is_vanilla: true,
        is_modded: false,
        is_proxy: false,
        badge: None,
        description: "Многопоточное серверное ядро от команды PaperMC, которое разбивает мир на независимые регионы и обрабатывает каждый регион в отдельном потоке CPU. Создано для крупных серверов с большим онлайном и рассредоточенными игроками.",
        source_url: "https://papermc.io/downloads/folia",
        logo_png: Some(FOLIA_LOGO_PNG),
    },
    CoreCatalogEntry {
        kind: CoreKind::Leaf,
        name: "Leaf",
        version_range: "1.20.4 - 26.3",
        is_vanilla: true,
        is_modded: false,
        is_proxy: false,
        badge: None,
        description: "Современный высокопроизводительный форк Paper, объединяющий лучшие патчи из Gale, Purpur и Pufferfish. Обеспечивает высокую стабильность TPS, асинхронный трекер сущностей и расширенные настройки оптимизации.",
        source_url: "https://www.leafmc.one/download",
        logo_png: Some(LEAF_LOGO_PNG),
    },
    CoreCatalogEntry {
        kind: CoreKind::CanvasMC,
        name: "CanvasMC",
        version_range: "1.20.2 - 26.3",
        is_vanilla: true,
        is_modded: false,
        is_proxy: false,
        badge: None,
        description: "Многопоточный форк Folia и Paper с фокусом на максимальную производительность, исправление багов регионализации и расширенный API для современных серверов с большим онлайном.",
        source_url: "https://canvasmc.io/downloads",
        logo_png: Some(CANVAS_LOGO_PNG),
    },
    CoreCatalogEntry {
        kind: CoreKind::Pufferfish,
        name: "Pufferfish",
        version_range: "1.17.1 - 1.21.10",
        is_vanilla: true,
        is_modded: false,
        is_proxy: false,
        badge: None,
        description: "Оптимизированный форк Paper для крупных серверов, добавляющий асинхронный трекинг сущностей, оптимизацию ИИ мобов (DAB), SIMD-ускорение и снижение нагрузки на процессор без потери совместимости с плагинами.",
        source_url: "https://pufferfish.host/downloads",
        logo_png: Some(PUFFERFISH_LOGO_PNG),
    },
    CoreCatalogEntry {
        kind: CoreKind::Patina,
        name: "Patina",
        version_range: "1.16.5 - 1.21",
        is_vanilla: true,
        is_modded: false,
        is_proxy: false,
        badge: None,
        description: "Лёгкий и производительный форк Paper, нацеленный на снижение задержек тиков и потребления памяти за счёт проверенных патчей сообщества при сохранении стабильной работы плагинов.",
        source_url: "https://github.com/PatinaMC/Patina",
        logo_png: None,
    },
    CoreCatalogEntry {
        kind: CoreKind::DivineMC,
        name: "DivineMC",
        version_range: "1.19.2 - 26.3",
        is_vanilla: true,
        is_modded: false,
        is_proxy: false,
        badge: None,
        description: "Многофункциональный форк Purpur от BX-Team с агрессивными оптимизациями (параллельный тик миров, асинхронный поиск пути), гибкой кастомизацией и улучшенной защитой сервера.",
        source_url: "https://bxteam.org/downloads/divinemc",
        logo_png: Some(DIVINEMC_LOGO_PNG),
    },
    CoreCatalogEntry {
        kind: CoreKind::PumpkinMC,
        name: "PumpkinMC",
        version_range: "0.1.0 - 26.3",
        is_vanilla: true,
        is_modded: false,
        is_proxy: false,
        badge: Some(CoreBadge::Framework),
        description: "Сверхбыстрый независимый сервер Minecraft, написанный с нуля на языке Rust. Потребляет минимум оперативной памяти, мгновенно запускается и использует многопоточность без ограничений JVM.",
        source_url: "https://pumpkinmc.org/",
        logo_png: Some(PUMPKIN_LOGO_PNG),
    },
    CoreCatalogEntry {
        kind: CoreKind::Minestom,
        name: "Minestom",
        version_range: "1.21.5 - 26.2",
        is_vanilla: true,
        is_modded: false,
        is_proxy: false,
        badge: Some(CoreBadge::Framework),
        description: "Мощный открытый серверный фреймворк на Java, написанный с нуля без кода Mojang. Создан для разработки сверхбыстрых мини-игр, лобби и кастомных режимов, выдерживающих тысячи игроков на одном узле.",
        source_url: "https://minestom.net/",
        logo_png: Some(MINESTOM_LOGO_PNG),
    },
    CoreCatalogEntry {
        kind: CoreKind::Fabric,
        name: "Fabric",
        version_range: "1.14 - 26.3",
        is_vanilla: false,
        is_modded: true,
        is_proxy: false,
        badge: None,
        description: "Лёгкий и быстрый модульный загрузчик модов, который обновляется почти мгновенно после выхода новых версий Minecraft. Отлично подходит для современных ванилла+ сборок и высокопроизводительных модовых серверов (Lithium, FerriteCore и др.).",
        source_url: "https://fabricmc.net/use/server/",
        logo_png: Some(FABRIC_LOGO_PNG),
    },
    CoreCatalogEntry {
        kind: CoreKind::Quilt,
        name: "Quilt",
        version_range: "1.14.4 - 26.3",
        is_vanilla: false,
        is_modded: true,
        is_proxy: false,
        badge: None,
        description: "Современный модульный загрузчик модов, выросший из экосистемы Fabric с расширенным API, улучшенной системой зависимостей и обратной совместимостью с большинством модов Fabric.",
        source_url: "https://quiltmc.org/en/install/server/",
        logo_png: Some(QUILT_LOGO_PNG),
    },
    CoreCatalogEntry {
        kind: CoreKind::Forge,
        name: "Forge",
        version_range: "1.1 - 26.3",
        is_vanilla: false,
        is_modded: true,
        is_proxy: false,
        badge: None,
        description: "Классический и самый известный загрузчик модов с огромной библиотекой масштабных индустриальных, магических и приключенческих модов на протяжении всей истории Minecraft.",
        source_url: "https://files.minecraftforge.net/",
        logo_png: Some(FORGE_LOGO_PNG),
    },
    CoreCatalogEntry {
        kind: CoreKind::NeoForge,
        name: "NeoForge",
        version_range: "1.20.2 - 26.3",
        is_vanilla: false,
        is_modded: true,
        is_proxy: false,
        badge: None,
        description: "Современный независимый форк Forge, развиваемый основной командой разработчиков для версий 1.20.2 и выше. Предлагает более чистый API, быстрые обновления и лучшую производительность модовых сборок.",
        source_url: "https://neoforged.net/",
        logo_png: Some(NEOFORGE_LOGO_PNG),
    },
    CoreCatalogEntry {
        kind: CoreKind::Mohist,
        name: "Mohist",
        version_range: "1.7.10 - 1.21.4",
        is_vanilla: true,
        is_modded: true,
        is_proxy: false,
        badge: None,
        description: "Гибридное серверное ядро, объединяющее поддержку модов Forge/NeoForge и плагинов Bukkit/Spigot/Paper в одном сервере. Позволяет одновременно запускать модовые сборки и привычные серверные плагины.",
        source_url: "https://mohistmc.com/downloadSoftware",
        logo_png: None,
    },
    CoreCatalogEntry {
        kind: CoreKind::Arclight,
        name: "Arclight",
        version_range: "1.14.4 - 26.3",
        is_vanilla: true,
        is_modded: true,
        is_proxy: false,
        badge: None,
        description: "Гибридное серверное ядро на базе Mixin, совмещающее загрузчики модов (Forge, Fabric, NeoForge) с API плагинов Bukkit/Spigot для стабильной работы сборок с плагинами.",
        source_url: "https://github.com/IzzelAliz/Arclight/releases",
        logo_png: None,
    },
    CoreCatalogEntry {
        kind: CoreKind::Velocity,
        name: "Velocity",
        version_range: "1.0.10 - 4.4.1",
        is_vanilla: false,
        is_modded: false,
        is_proxy: true,
        badge: None,
        description: "Современный высокопроизводительный прокси-сервер от команды PaperMC для объединения нескольких Minecraft-серверов в единую сеть. Отличается минимальной задержкой, высокой пропускной способностью и современной защитой форвардинга.",
        source_url: "https://papermc.io/downloads/velocity",
        logo_png: Some(VELOCITY_LOGO_PNG),
    },
    CoreCatalogEntry {
        kind: CoreKind::BungeeCord,
        name: "BungeeCord",
        version_range: "1.0 - 26.1",
        is_vanilla: false,
        is_modded: false,
        is_proxy: true,
        badge: None,
        description: "Классический прокси-сервер от команды SpigotMC, позволяющий связать несколько серверов Minecraft в общую сеть с бесшовным переходом игроков между мирами и богатой экосистемой прокси-плагинов.",
        source_url: "https://www.spigotmc.org/wiki/bungeecord/",
        logo_png: Some(BUNGEECORD_LOGO_PNG),
    },
];

pub fn catalog_entry(kind: CoreKind) -> &'static CoreCatalogEntry {
    CORE_CATALOG
        .iter()
        .find(|e| e.kind == kind)
        .unwrap_or(&CORE_CATALOG[0])
}
