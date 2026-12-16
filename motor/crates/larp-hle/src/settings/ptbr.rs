//! The menu's texts in Brazilian Portuguese: the product's only language on
//! screen. The files, the log and the environment keep their own words
//! (keys and values as stored); this puts them into Portuguese where they
//! are shown.

use larp_game::settings::{Setting, When};

use crate::modules::gameinput::mnk;
use crate::vehicle::AutoCenterMode;

use super::menu::ControlRow;

/// Each option's name and what it does, by its key.
const SETTINGS: &[(&str, &str, &str)] = &[
    ("display_mode", "Modo de janela", "Sem bordas: ocupa o monitor inteiro, com Alt+Tab instantâneo. Janela: janela comum, com moldura. Alt+Enter alterna durante o jogo."),
    ("hdr", "HDR10", "Saída em HDR10. Requer o HDR do Windows ligado na tela; caso contrário, a imagem sai em SDR."),
    ("hdr_peak_brightness", "Brilho de pico do HDR", "Realces mais claros em HDR, em nits. Use o pico da sua tela. O padrão do jogo é 1000."),
    ("hdr_black_level", "Nível de preto do HDR", "Quão escuras ficam as sombras em HDR. Menor dá pretos mais profundos. O padrão do jogo é 50."),
    ("hdr_brightness", "Brilho do HDR", "Brilho geral da imagem em HDR. Os realces ficam abaixo do brilho de pico. O padrão do jogo é 50."),
    ("hdr_paper_white", "Brilho da interface em HDR", "Brilho da interface, dos menus do jogo e dos painéis F9 e F10 em HDR, em nits. O padrão é 150."),
    ("frame_rate", "Limite de quadros", "Quadros por segundo que o jogo busca: o intervalo de quadros pedido e o menor passo do relógio do jogo."),
    ("upscaler", "Upscaler", "Do jogo (TAAU) usa o upscaler do próprio jogo. Escolha DLSS, FSR ou XeSS para mudar a escala de renderização."),
    ("upscaler_mode", "Modo do upscaler", "Series S usa Qualidade por padrão (1280x720 em 1920x1080), Series X usa Desempenho. DLAA nativo na Series S é experimental até 2560x1440."),
    ("upscaler_sharpening", "Nitidez do upscaler", "Força da nitidez na imagem ampliada: RCAS ou CAS com DLSS, RCAS com FSR, nenhuma com o upscaler do jogo."),
    ("upscaler_sharpener", "Filtro de nitidez do DLSS", "Filtro usado com DLSS: AMD RCAS (com redução de ruído, padrão) ou AMD CAS (contraste adaptativo). Troca na hora."),
    ("ray_reconstruction", "Ray Reconstruction", "Usa o DLSS para limpar o ruído de reflexos e sombras com ray tracing. Requer nvngx_dlssd.dll."),
    ("neural_rendering", "Neural Rendering (DLSS)", "Desligado por padrão. Requer upscaler e os runtimes (Sistema). RTX 50 usa o NGX da NVIDIA; RTX 20 a 40 usam openNR."),
    ("neural_rendering_scale", "Resolução do Neural Rendering", "Resolução do modelo. Valores menores aliviam a placa e perdem detalhe fino. A resolução da tela não muda."),
    ("frame_warp", "Reflex 2 Frame Warp", "Experimental. Ajusta a visão 3D à sua mira. Requer RTX, nvngx_latewarp.dll e um upscaler. Sozinho ou com DLSS FG, não com FG do FSR/XeSS."),
    ("frame_warp_reach", "Alcance do Frame Warp", "Graus que o Frame Warp pode girar um quadro (menos na terceira pessoa, em veículos e com FPS baixo). Acima de 1.9 há mais borrão nas bordas."),
    ("rain_fix", "Correção de chuva (F10)", "Padrão segue o launcher. Ligado ou desligado vale na hora. Missões e cenas mantêm a chuva delas."),
    ("frame_generation", "Geração de quadros", "Quadros gerados entre os do jogo: um, dois ou três para cada (2x a 4x). Requer upscaling DLSS, FSR ou XeSS."),
    ("frame_generator", "Gerador de quadros", "Quem gera os quadros: NVIDIA DLSS (RTX 40/50), AMD FSR (2x em qualquer placa) ou Intel XeSS (vale após reiniciar)."),
    ("reflex", "NVIDIA Reflex", "Começa a lógica de cada quadro o mais tarde possível, reduzindo o atraso dos comandos. Boost mantém o clock máximo. Só NVIDIA."),
    ("texture_detail", "Detalhe de textura", "Texturas em streaming 1 ou 2 níveis menos detalhadas; cada nível poupa cerca de 75% da VRAM das texturas próximas (veja F9)."),
    ("depth_of_field", "Profundidade de campo", "Experimental. Desligado: sem o desfoque de profundidade, tudo fica em foco."),
    ("first_person", "Visão em primeira pessoa", "A visão dos olhos do personagem, a pé e dirigindo. F7 também alterna. Só funciona em versões compatíveis do jogo."),
    ("first_person_fov", "Campo de visão", "Campo de visão horizontal da primeira pessoa, de base em 16:9. O zoom continua funcionando."),
    ("vignette", "Vinheta", "Experimental. Desligado: os cantos da imagem não são escurecidos (a passada final fica um pouco mais lenta)."),
    ("aim_vignette", "Vinheta ao mirar e correr", "Experimental. Desligado: sem a vinheta escura ao mirar ou andar rápido; a exposição também fica como está."),
    ("dark_edges", "Bordas escuras da tela", "Experimental, parcial: se aparecerem blocos quadrados, religue. Desligado: topo, base e lados não escurecem."),
    ("heat_haze", "Distorção de calor", "Experimental. Desligado: sem a ondulação de calor; o céu e a atmosfera continuam."),
    ("draw_scale", "Distância de desenho", "Escala a distância de detalhes de objetos e grama; abaixo de 100% também descarta objetos pequenos para aliviar a CPU."),
    ("crowd_density", "Densidade de pedestres", "Escala na hora a densidade de pedestres e cenas (0% a 150%) para aliviar a CPU. Só em versões compatíveis do jogo."),
    ("traffic_density", "Densidade de tráfego", "Escala na hora os veículos em movimento e estacionados (0% a 150%). Só em versões compatíveis do jogo."),
    ("scaling_mode", "Escala de renderização (jogo)", "Tamanho de renderização do próprio jogo como parte da saída; com upscaler ligado, o modo dele é que vale."),
    ("taa", "Anti-aliasing temporal", "O anti-aliasing temporal do jogo: 0 desativa, acima de 0 ativa (1 é o padrão do jogo)."),
    ("motion_blur", "Desfoque de movimento", "O desfoque de movimento do jogo."),
    ("motion_blur_limit", "Limite do desfoque de movimento", "Comprimento máximo do desfoque de movimento (o padrão do jogo é 16)."),
    ("motion_blur_scale", "Escala do desfoque de movimento", "Intensidade do desfoque de movimento, um fator sobre o comprimento dele (o padrão do jogo é 1)."),
    ("gamma", "Gama", "O gama da imagem, 2,4 no padrão 15 do jogo (gama x 0,0533 + 1,6)."),
    ("sync_interval", "Intervalo de sincronização", "Atualizações de tela por quadro; define a taxa de quadros somente enquanto o limite de taxa de quadros é 0."),
    ("panel_scale", "Tamanho do painel F9", "Aumenta ou diminui o painel de desempenho e o texto dele. Tamanhos grandes encolhem para caber na tela."),
    ("perf_alerts", "Alertas de desempenho", "Automático avisa só quando VRAM, memória ou shaders prejudicam o FPS (F11 oculta). Sempre mostra o que limita o FPS no topo. Desligado: nada."),
    ("desired_fps", "Taxa de quadros desejada", "Uma taxa de quadros que o jogo mantém junto ao limite; não foi encontrado nenhum código que leia esse valor."),
    ("directional_shadow_quality", "Qualidade de sombra do sol", "Qualidade das sombras do sol."),
    ("global_illumination_quality", "Qualidade da iluminação global", "Qualidade da iluminação global."),
    ("graphics_quality_preset", "Predefinição gráfica", "O número da predefinição gráfica do jogo; não foi encontrado nenhum código que leia esse valor."),
    ("lighting_quality", "Qualidade da iluminação", "Qualidade da iluminação."),
    ("local_shadow_quality", "Qualidade de sombra local", "Qualidade das sombras de luzes locais."),
    ("mirror_quality", "Qualidade de espelhos", "Qualidade dos reflexos de espelhos."),
    ("particle_quality", "Qualidade de partículas", "Qualidade das partículas."),
    ("reflection_quality", "Qualidade de reflexos", "Qualidade dos reflexos."),
    ("subsurface_scatter_quality", "Espalhamento subsuperficial", "Qualidade do espalhamento subsuperficial (pele e semelhantes)."),
    ("tessellation", "Tesselação", "Nível de tesselação."),
    ("texture_quality", "Qualidade de textura", "Qualidade de textura; não foi encontrado nenhum código que leia esse valor."),
    ("volumetrics_quality", "Qualidade volumétrica", "Qualidade dos efeitos volumétricos (neblina, feixes de luz)."),
    ("water_quality", "Qualidade da água", "Qualidade da água."),
    ("async_compute_enabled", "Computação assíncrona", "Permite que o jogo execute trabalho na fila de computação assíncrona."),
    ("alpha_transmission", "Luz em superfícies finas", "Qualidade da luz através de superfícies finas (folhas, tecido)."),
    ("bvh_quality", "Qualidade de estruturas RT", "Qualidade das estruturas de ray tracing."),
    ("damage_models_enabled", "Modelos de dano", "Modelos de dano de veículos e objetos."),
    ("decal_quality", "Qualidade de decalques", "Qualidade dos decalques."),
    ("decoration_resolution_shift", "Redução de textura decorativa", "Resolução das texturas de decoração, reduzida em potências de dois."),
    ("deepsurface_quality", "Qualidade superfície profunda", "Qualidade de superfícies profundas (neve, lama, areia que se deforma)."),
    ("directional_screen_space_shadow_quality", "Sombras do sol em tela", "Qualidade das sombras do sol em espaço de tela."),
    ("fur_display_quality", "Qualidade de pelagem", "Qualidade da pelagem."),
    ("grass_lod", "Distância de detalhe da grama", "Escala de distância do detalhe da grama."),
    ("hair_gpu_memory_budget", "Orçamento de memória de cabelo", "Orçamento de memória de cabelo na placa."),
    ("hair_simulation_quality", "Qualidade de cabelo simulado", "Qualidade da simulação de cabelo."),
    ("lod_scale", "Distância de detalhe de objetos", "Escala da distância em que os objetos aparecem detalhados."),
    ("tex_lod_scale_global", "Distância de textura: todas", "Escala da distância de detalhe de todas as texturas."),
    ("tex_lod_scale_mat_high", "Dist. textura: material alto", "Escala da distância de detalhe de materiais de alto detalhe."),
    ("tex_lod_scale_mat_med", "Dist. textura: material médio", "Escala da distância de detalhe de materiais de médio detalhe."),
    ("tex_lod_scale_mat_low", "Dist. textura: material baixo", "Escala da distância de detalhe de materiais de baixo detalhe."),
    ("tex_lod_scale_buildings", "Distância de textura: prédios", "Escala da distância de detalhe das texturas de prédios."),
    ("tex_lod_scale_objects", "Distância de textura: objetos", "Escala da distância de detalhe das texturas de objetos."),
    ("tex_lod_scale_hd", "Dist. textura: modelos HD", "Escala da distância de detalhe de modelos em alta definição."),
    ("tex_lod_scale_orphan_hd", "Dist. textura: HD avulsos", "Escala da distância de detalhe de modelos HD sem modelo pai."),
    ("tex_lod_scale_lod", "Distância de textura: longe", "Escala da distância de detalhe de modelos distantes."),
    ("tex_lod_scale_slod1", "Dist. textura: muito longe 1", "Escala da distância de detalhe de modelos muito distantes, nível 1."),
    ("tex_lod_scale_slod2", "Dist. textura: muito longe 2", "Escala da distância de detalhe de modelos muito distantes, nível 2."),
    ("tex_lod_scale_slod3", "Dist. textura: muito longe 3", "Escala da distância de detalhe de modelos muito distantes, nível 3."),
    ("tex_lod_scale_slod4", "Dist. textura: muito longe 4", "Escala da distância de detalhe de modelos muito distantes, nível 4."),
    ("small_cull_threshold", "Descarte de objetos pequenos", "Tamanho abaixo do qual objetos pequenos não são desenhados."),
    ("max_tex_upgrades_per_frame", "Melhorias de textura por quadro", "Máximo de texturas que o streaming melhora a cada quadro."),
    ("texture_streaming_quality", "Streaming de texturas", "Qualidade do streaming de texturas."),
    ("lens_flares_screen_res_div_exponent", "Resol. de reflexos de lente", "Resolução dos reflexos de lente, reduzida em potência de dois em relação à tela."),
    ("ped_max_texture_quality", "Limite de textura de pessoas", "Maior qualidade de textura das pessoas."),
    ("ped_prop_max_texture_quality", "Limite de textura de acessórios", "Maior qualidade de textura dos acessórios das pessoas."),
    ("pom_quality", "Qualidade oclusão paralaxe", "Qualidade do mapeamento de oclusão por paralaxe."),
    ("rt_directional_shadows", "Sombras do sol por ray tracing", "Sombras do sol por ray tracing."),
    ("rt_local_shadows", "Sombras locais por ray tracing", "Sombras de luzes locais por ray tracing."),
    ("rt_lod_light_shadows", "Sombras de luzes distantes RT", "Sombras de luzes distantes por ray tracing."),
    ("rt_dynamic_shadows", "Sombras móveis por RT", "Sombras de objetos em movimento por ray tracing."),
    ("shadow_alpha_shadow_quality", "Qualidade sombras translúcidas", "Qualidade das sombras de superfícies translúcidas."),
    ("shadow_alpha_tinted_shadows", "Sombras translúcidas coloridas", "Sombras coloridas de superfícies translúcidas."),
    ("shadow_grass_shadows", "Sombras da grama", "Qualidade das sombras da grama."),
    ("shadow_long_shadows", "Sombras longas", "Sombras longas."),
    ("shadow_particle_shadows", "Sombras de partículas", "Sombras de partículas."),
    ("shadow_soft_shadows", "Sombras suaves", "Sombras suaves."),
    ("sharpen_intensity", "Intensidade de nitidez (av.)", "Uma segunda intensidade de nitidez, da parte avançada; não foi encontrado nenhum código que leia esse valor."),
    ("ssro_sample_count", "Amostras em espaço de tela", "Amostras do reflexo e da oclusão em espaço de tela."),
    ("transfer_queues_enabled", "Filas de transferência", "Permite que o jogo use suas filas de transferência."),
    ("tree_quality", "Qualidade de árvores", "Qualidade das árvores."),
    ("tree_tessellation_enabled", "Tesselação de árvores", "Tesselação de árvores."),
    ("imposter_quality", "Qualidade de impostores", "Qualidade dos impostores (substitutos planos para objetos distantes)."),
    ("vehicle_lod_bias", "Viés de detalhe de veículos", "Viés de detalhe de veículos."),
    ("vehicle_max_texture_quality", "Limite de textura de veículos", "Maior qualidade de textura dos veículos."),
    ("vehicle_hd_count", "Veículos em alta definição", "Veículos em alta definição ao mesmo tempo."),
    ("volumetrics_lighting_quality", "Qualidade de luz volumétrica", "Qualidade da iluminação de efeitos volumétricos."),
    ("volumetrics_raymarch_resolution_unclamped", "Volumetria em resolução total", "Ray marching de efeitos volumétricos sem limitação de resolução."),
    ("water_lighting_quality", "Qualidade de iluminação da água", "Qualidade da iluminação da água."),
    ("water_reflection_res_x", "Largura do reflexo da água", "Largura do reflexo da água."),
    ("water_reflection_res_y", "Altura do reflexo da água", "Altura do reflexo da água."),
    ("water_reflection_ssr", "Reflexo da água em tela", "Reflexos em espaço de tela na água."),
    ("water_simulation_quality", "Qualidade da simulação da água", "Qualidade da simulação da água."),
    ("water_surface_wave_sim_quality", "Simulação de ondas da água", "Qualidade da simulação de ondas da superfície da água."),
    ("water_tessellation_quality", "Tesselação da água", "Tesselação da água."),
    ("weapon_max_texture_quality", "Limite de textura de armas", "Maior qualidade de textura das armas."),
    ("world_height_shadow_quality", "Qualidade sombra do relevo", "Qualidade das sombras do mapa de altura do mundo."),
    ("map_msaa", "Multiamostragem do mapa", "Multiamostragem do mapa."),
    ("vrs_enabled", "Sombreamento de taxa variável", "Sombreamento de taxa variável."),
    ("timecycle_quality", "Qualidade do ciclo de horário", "Qualidade dos efeitos de hora do dia."),
    ("manual_mip_bias", "Viés de nível de textura", "Viés somado manualmente (abaixo de 0 mais nítido, acima de 0 mais borrado)."),
];

/// Each key binding's name and what it does, by its key in `bindings.ini`.
const BINDS: &[(&str, &str, &str)] = &[
    ("MoveUp", "Frente / Acelerar", "Avança a pé; no veículo, acelera com a direção pelo teclado ligada."),
    ("MoveDown", "Trás / Frear", "Recua a pé; no veículo, freia ou dá ré com a direção pelo teclado ligada."),
    ("MoveLeft", "Esquerda / Virar à esq.", "Analógico esquerdo para a esquerda."),
    ("MoveRight", "Direita / Virar à dir.", "Analógico esquerdo para a direita."),
    ("Sprint", "Corrida automática (opcional)", "Tecla extra só para correr em movimento (segue o Modo de corrida). Sem tecla por padrão."),
    ("RT", "Atirar / Gatilho direito", "Segure O para meio gatilho; com Alt, 9/0 (fileira de cima) diminuem/aumentam. Soltar O restaura."),
    ("LT", "Mirar / Gatilho esquerdo", "Segure U para meio gatilho; com Alt, 7/8 (fileira de cima) diminuem/aumentam. Soltar U restaura."),
    ("A", "Correr / Confirmar (A)", "Botão A: correr, nadar mais rápido e confirmar nos menus."),
    ("B", "Recarregar / Cancelar (B)", "Botão B: recarregar, cancelar ou voltar."),
    ("X", "Pular / Atacar (X)", "Botão X: pular, escalar, pular com o barco, direção automática, câmeras e troca de arma ao volante."),
    ("Y", "Entrar / Sair de veículo (Y)", "Botão Y do controle."),
    ("LB", "Roda de armas (LB)", "Botão superior esquerdo do controle."),
    ("RB", "Cobertura / Tiro do carro (RB)", "Botão superior direito do controle."),
    ("LS", "Agachar / Marcha (LS)", "Agachar a pé. Ao dirigir, Shift/Ctrl inclinam. Em voo, as teclas de arfagem têm prioridade."),
    ("RS", "Olhar para trás (RS)", "Clique do analógico direito."),
    ("Focus", "Foco / Especial (LS+RS)", "Pressiona LS e RS juntos em uma só tecla."),
    ("Menu", "Pausa / Menu (Start)", "Abre o menu de pausa."),
    ("View", "Câmera / Mapa (View)", "Muda a distância da câmera ou abre o mapa em aeronaves."),
    ("DpadUp", "D-pad Cima (celular)", "D-pad para cima: celular."),
    ("DpadDown", "D-pad Baixo", "D-pad para baixo: navegação rápida."),
    ("DpadLeft", "D-pad Esquerda", "D-pad para a esquerda: menu do veículo."),
    ("DpadRight", "D-pad Direita / Interagir", "D-pad para a direita: interagir e menu do parceiro."),
    ("Horn", "Buzina", "Buzina ao dirigir. Ctrl e Shift ficam reservados para inclinar."),
    ("Handbrake", "Freio de mão (A)", "Freio de mão em veículos terrestres com a direção pelo teclado (barcos usam Espaço para pular)."),
    ("AircraftYawLeft", "Avião: guinada à esq. (X)", "Guinada à esquerda em aeronaves, com a direção pelo teclado."),
    ("AircraftYawRight", "Avião: guinada à dir. (B)", "Guinada à direita em aeronaves, com a direção pelo teclado. Delete desativa."),
    ("AircraftPitchForward", "Avião: nariz para baixo", "Abaixa o nariz. Com as duas teclas de arfagem, frente/trás passam a ser o acelerador."),
    ("AircraftPitchBack", "Avião: nariz para cima", "Levanta o nariz. Limpe uma das duas para frente/trás voltarem a ser a arfagem."),
    ("AircraftGear", "Avião: trem de pouso (LS)", "Recolhe ou baixa o trem de pouso. Tem prioridade sobre o arremesso rápido."),
    ("Headlights", "Faróis (ações nativas)", "Liga e desliga os faróis sem abaixar. Requer as ações nativas do PC ligadas."),
    ("QuickThrow", "Arremesso rápido / Detonar", "Arremessa ao mirar e detona explosivos. Requer as ações nativas do PC ligadas."),
    ("SwitchShoulder", "Trocar de ombro (mirando)", "Troca o ombro da câmera ao mirar a pé, sem pular. Requer as ações nativas do PC."),
    ("Dive", "Mergulhar", "Mergulha ao nadar. Requer as ações nativas do PC ligadas."),
    ("VehicleAim", "Mirar de dentro do veículo", "Mira do carro ou barco sem frear nem abrir a roda de armas. Requer as ações nativas do PC."),
    ("RightStickMouse", "Mouse -> analógico direito", "Segure para usar o mouse como analógico direito em 360 graus (ligação direta, arrombamento, pesca)."),
    ("LookUp", "Analógico dir.: cima (jogos)", "Alternativa no teclado. Segure o modificador (Alt) para ter WASD completo nos veículos."),
    ("LookDown", "Analógico dir.: baixo (jogos)", "Alternativa no teclado para minijogos."),
    ("LookLeft", "Analógico dir.: esq. (jogos)", "Alternativa no teclado para minijogos."),
    ("LookRight", "Analógico dir.: dir. (jogos)", "Alternativa no teclado para minijogos."),
];

/// The option's name and help.
pub(super) fn setting(def: &Setting) -> (String, String) {
    SETTINGS
        .iter()
        .find(|s| s.0 == def.key)
        .map_or_else(|| (def.label.to_owned(), def.about.to_owned()), |s| (s.1.to_owned(), s.2.to_owned()))
}

#[cfg(test)]
pub(super) fn setting_known(key: &str) -> bool {
    SETTINGS.iter().any(|s| s.0 == key)
}

#[cfg(test)]
pub(super) fn bind_known(key: &str) -> bool {
    BINDS.iter().any(|s| s.0 == key)
}

/// A binding's name, for the menu.
pub(super) fn bind_label(control: &mnk::ControlMeta) -> &'static str {
    BINDS.iter().find(|b| b.0 == control.key).map_or(control.label, |b| b.1)
}

/// A stored value (an option's choice, a binding's state) as shown.
pub(super) fn value(stored: &str) -> String {
    let shown = match stored {
        "on" => "ligado",
        "off" => "desligado",
        "auto (1.5s)" => "automático (1,5 s)",
        "auto" => "automático",
        "always" => "sempre",
        "keys" => "teclas",
        "tap" => "toques",
        "holda" => "segurar A",
        "click" => "clique (LS)",
        "hold" => "segurar (LS)",
        "borderless" => "sem bordas",
        "windowed" => "janela",
        "native" => "nativo",
        "ultra quality" => "ultra qualidade",
        "quality" => "qualidade",
        "balanced" => "equilibrado",
        "performance" => "desempenho",
        "ultra performance" => "ultra desempenho",
        "low" => "baixo",
        "medium" => "médio",
        "high" => "alto",
        "full" => "completo",
        "1 level down" => "1 nível abaixo",
        "2 levels down" => "2 níveis abaixo",
        "game" => "do jogo",
        "default" => "padrão",
        "launcher" => "do launcher",
        "DLSS where the card has it, else FSR" => "DLSS ou FSR",
        "dlss" => "DLSS",
        "fsr" => "FSR",
        "xess" => "XeSS",
        "rcas" => "RCAS",
        "cas" => "CAS",
        other => other,
    };
    shown.to_owned()
}

/// Key names as `bindings.ini` writes them, as shown.
pub(super) fn keys(stored: &str) -> String {
    stored
        .split(", ")
        .map(|key| match key {
            "(off)" => "(desligado)",
            "(unbound)" => "(sem tecla)",
            "none" => "nenhuma",
            "Space" => "Espaço",
            "Up" => "Seta cima",
            "Down" => "Seta baixo",
            "Left" => "Seta esq.",
            "Right" => "Seta dir.",
            "WheelUp" => "Roda cima",
            "WheelDown" => "Roda baixo",
            other => other,
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// When a change takes effect.
pub(super) fn when(when: When) -> String {
    match when {
        When::Now => "Passa a valer imediatamente.".to_owned(),
        When::Reset => "Passa a valer imediatamente: o jogo recria os recursos do renderizador.".to_owned(),
        When::Start(why) => {
            let why = match why {
                "the title queries HDR capability once at startup" => "o jogo consulta o HDR só ao abrir",
                "the title's shaders are translated with it once, at start" => "os shaders são traduzidos ao abrir",
                "the title's code is patched for it once, before it runs" => "o código do jogo é ajustado ao abrir",
                "a crash was reported after changing reflections during play" => "trocar durante o jogo pode travar",
                "no hook of the condition of the settings manager's update" => "versão do jogo sem suporte à troca na hora",
                "none of DLSS, FSR and XeSS is there, or no hook of the title's frame reset" => "DLSS, FSR e XeSS indisponíveis",
                _ => "o jogo só lê ao abrir",
            };
            format!("Passa a valer na próxima inicialização ({why}).")
        }
    }
}

/// A controls row: its name, its value as it stands and what it does.
pub(super) fn control_row(row: ControlRow) -> (String, String, String) {
    let on = |on: bool| value(if on { "on" } else { "off" });
    let (label, shown, about): (&str, String, &str) = match row {
        ControlRow::AimSensitivity => (
            "Sensibilidade da mira",
            format!("{:.4}", mnk::aim_sensitivity()),
            "Sensibilidade direta do mouse (radianos por contagem). [ e ] ajustam na hora.",
        ),
        ControlRow::StickSensitivity => (
            "Sensibilidade do analógico",
            format!("{:.3}", mnk::stick_sensitivity()),
            "Velocidade do mouse como analógico direito (roda de armas e Alt).",
        ),
        ControlRow::InvertY => ("Inverter eixo Y", on(mnk::invert_y()), "Inverte o movimento vertical da mira com o mouse."),
        ControlRow::SprintMode => (
            "Modo de corrida",
            value(mnk::sprint_mode().as_str()),
            "Como a corrida automática funciona: toques no A, A segurado, clique ou LS segurado (FPS padrão).",
        ),
        ControlRow::KeyboardDriving => (
            "Direção pelo teclado",
            on(mnk::keyboard_driving_setting()),
            "W/S aceleram e freiam, Shift/Ctrl inclinam, Espaço freio de mão, Q/E guinada, G marcha. F5 alterna.",
        ),
        ControlRow::VehicleAutoCenter => (
            "Centralizar câmera no veículo",
            value(match mnk::vehicle_auto_center_mode() {
                AutoCenterMode::Off => "off",
                AutoCenterMode::Auto => "auto (1.5s)",
                AutoCenterMode::On => "on",
            }),
            "Automático (1,5 s após o mouse), desligado (nunca) ou ligado (como no jogo). F8 alterna.",
        ),
        ControlRow::NativeActions => (
            "Ações nativas do PC",
            on(mnk::native_actions_enabled()),
            "Comandos diretos: troca de arma na roda, H faróis, G arremesso, X ombro, Ctrl mergulho, mira no carro.",
        ),
        ControlRow::WheelWeaponSwitch => (
            "Trocar arma na rodinha",
            on(mnk::wheel_weapon_switch_enabled()),
            "A rodinha do mouse troca de arma a pé e de item na roda de armas. Mapa e menus não mudam.",
        ),
        ControlRow::AutoPadLayout => (
            "Layout automático do controle",
            on(mnk::auto_pad_layout_enabled()),
            "Adapta as teclas a pé ao layout de controle do jogo. Desligado envia os botões que você mapeou.",
        ),
        ControlRow::PromptStyle => (
            "Ícones dos botões",
            value(mnk::prompt_mode().as_str()),
            "Ícones na tela: automático (teclas do PC com bindings.ini), teclas, xbox ou playstation.",
        ),
        ControlRow::Bind(i) => {
            let control = &mnk::CONTROLS[i];
            let about = BINDS.iter().find(|b| b.0 == control.key).map_or(control.about, |b| b.2);
            (bind_label(control), keys(&mnk::format_binding(control.key)), about)
        }
        ControlRow::ResetDefaults => (
            "Restaurar controles padrão",
            "pressione Enter".to_owned(),
            "Restaura todas as configurações e teclas de mouse e teclado no bindings.ini.",
        ),
    };
    (label.to_owned(), shown, about.to_owned())
}
