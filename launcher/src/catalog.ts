import type { Config, Values } from './types'

export type SettingTabTarget = 'video' | 'graphics' | 'performance'

export interface SettingMeta {
  tab: SettingTabTarget
  section: string
  label: string
  description: string
}

export const SETTING_SECTIONS: Record<SettingTabTarget, string[]> = {
  video: ['Tela e Sincronizacao', 'Upscaling, Anti-Aliasing e Frame Gen'],
  graphics: [
    'Texturas e Materiais',
    'Agua e Fluidos',
    'Terreno, Vegetacao e Distancia',
    'Sombras, Iluminacao e Ray Tracing',
    'Pos-Processamento e Mundo',
    'Avancado',
  ],
  performance: ['Motor, Filas e Sistema'],
}

export const SETTING_CATALOG: Record<string, SettingMeta> = {
  // Video & Tela -> Tela e Sincronizacao
  resolution: {
    tab: 'video',
    section: 'Tela e Sincronizacao',
    label: 'Resolucao de Saida',
    description: 'Tamanho da janela e dos buffers de saida aplicados ao iniciar o jogo.',
  },
  display_mode: {
    tab: 'video',
    section: 'Tela e Sincronizacao',
    label: 'Modo de Janela',
    description: 'Sem bordas preenche o monitor inteiro com Alt+Tab instantaneo. Alt+Enter alterna durante o jogo.',
  },
  sync_interval: {
    tab: 'video',
    section: 'Tela e Sincronizacao',
    label: 'V-Sync (Sincronizacao Vertical)',
    description: 'Controla o intervalo de sincronizacao vertical do jogo (Desligado ou 1 a 4 ciclos).',
  },
  hdr: {
    tab: 'video',
    section: 'Tela e Sincronizacao',
    label: 'Saida HDR10',
    description: 'Ativa saida HDR10 quando usado em um monitor compativel com HDR no Windows.',
  },
  frame_rate: {
    tab: 'video',
    section: 'Tela e Sincronizacao',
    label: 'Limite de FPS',
    description: 'Trava a taxa maxima de quadros do jogo em 30, 40, 60 ou mais.',
  },
  desired_fps: {
    tab: 'video',
    section: 'Tela e Sincronizacao',
    label: 'FPS Alvo Interno',
    description: 'Meta secundaria de taxa de quadros consultada por ajustes internos da engine.',
  },
  gamma: {
    tab: 'video',
    section: 'Tela e Sincronizacao',
    label: 'Brilho / Gama',
    description: 'Ajuste de curva de brilho da imagem final (padrao 0).',
  },

  // Video & Tela -> Upscaling, Anti-Aliasing e Frame Gen
  upscaler: {
    tab: 'video',
    section: 'Upscaling, Anti-Aliasing e Frame Gen',
    label: 'Tecnologia de Upscaling',
    description: 'Escolhe entre NVIDIA DLSS, AMD FSR, Intel XeSS ou o upscaler proprio do jogo.',
  },
  upscaler_mode: {
    tab: 'video',
    section: 'Tela e Sincronizacao',
    label: 'Resolucao de Renderizacao',
    description: 'Controla a escala interna com DLSS, FSR ou XeSS sem alterar a Resolucao de Saida: 100%, 77%, 67%, 58%, 50% ou 33%. No Series S, Nativo usa Qualidade.',
  },
  taa: {
    tab: 'video',
    section: 'Upscaling, Anti-Aliasing e Frame Gen',
    label: 'Anti-Aliasing Temporal (TAA)',
    description: 'Anti-serrilhamento temporal nativo da engine (0 desativa; 1 e o padrao).',
  },
  map_msaa: {
    tab: 'video',
    section: 'Upscaling, Anti-Aliasing e Frame Gen',
    label: 'Anti-Aliasing do Mapa (MSAA)',
    description: 'Suavizacao MSAA para linhas e icones do mapa e minimapa.',
  },
  scaling_mode: {
    tab: 'video',
    section: 'Upscaling, Anti-Aliasing e Frame Gen',
    label: 'Escala de Renderizacao Nativa',
    description: 'Proporcao interna usada apenas quando o upscaler nativo do jogo esta ativo.',
  },
  upscaler_sharpening: {
    tab: 'video',
    section: 'Upscaling, Anti-Aliasing e Frame Gen',
    label: 'Nitidez do Upscaler',
    description: 'Forca do filtro de nitidez pos-upscaling (0 desliga ate 1.0 maximo).',
  },
  upscaler_sharpener: {
    tab: 'video',
    section: 'Upscaling, Anti-Aliasing e Frame Gen',
    label: 'Filtro de Nitidez',
    description: 'Escolhe entre AMD RCAS (menos artefatos) e AMD CAS (maior contraste de bordas).',
  },
  sharpen_intensity: {
    tab: 'video',
    section: 'Upscaling, Anti-Aliasing e Frame Gen',
    label: 'Intensidade Extra de Nitidez',
    description: 'Parametro avancado secundario de nitidez na cadeia grafica da engine.',
  },
  ray_reconstruction: {
    tab: 'video',
    section: 'Upscaling, Anti-Aliasing e Frame Gen',
    label: 'DLSS Ray Reconstruction',
    description: 'Substitui os denoisers de Ray Tracing pelo modelo neural DLSS RR em GPUs RTX.',
  },
  frame_generation: {
    tab: 'video',
    section: 'Upscaling, Anti-Aliasing e Frame Gen',
    label: 'Geracao de Quadros (Frame Gen)',
    description: 'Gera quadros intermediarios (2x, 3x ou 4x). Requer DLSS, FSR ou XeSS ativo.',
  },
  frame_generator: {
    tab: 'video',
    section: 'Upscaling, Anti-Aliasing e Frame Gen',
    label: 'Motor de Geracao de Quadros',
    description: 'Seleciona NVIDIA DLSS FG, AMD FSR FG ou Intel XeSS FG para gerar os quadros extras.',
  },
  reflex: {
    tab: 'video',
    section: 'Upscaling, Anti-Aliasing e Frame Gen',
    label: 'NVIDIA Reflex (Baixa Latencia)',
    description: 'Sincroniza CPU e GPU para reduzir o atraso de resposta dos controles e mouse.',
  },
  frame_warp: {
    tab: 'video',
    section: 'Upscaling, Anti-Aliasing e Frame Gen',
    label: 'NVIDIA Frame Warp (Reflex 2)',
    description: 'Reprojeta o quadro mais recente com o movimento de mouse antes de enviar ao monitor.',
  },

  // Graficos e Mundo -> Texturas e Materiais
  texture_detail: {
    tab: 'graphics',
    section: 'Texturas e Materiais',
    label: 'Detalhe de Texturas (Mips)',
    description: 'Reduz o nivel maximo de texturas transmitidas em 1 a 3 niveis para economizar VRAM.',
  },
  texture_quality: {
    tab: 'graphics',
    section: 'Texturas e Materiais',
    label: 'Qualidade Geral de Texturas',
    description: 'Nivel de qualidade geral de texturas na tabela de graficos da engine.',
  },
  texture_streaming_quality: {
    tab: 'graphics',
    section: 'Texturas e Materiais',
    label: 'Qualidade do Streaming de Texturas',
    description: 'Define prioridade e agressividade com que texturas do mundo sao carregadas.',
  },
  manual_mip_bias: {
    tab: 'graphics',
    section: 'Texturas e Materiais',
    label: 'LOD Bias de Texturas',
    description: 'Ajuste manual de nitidez/mip bias (negativo fica mais nitido, positivo mais suave).',
  },
  max_tex_upgrades_per_frame: {
    tab: 'graphics',
    section: 'Texturas e Materiais',
    label: 'Upgrades de Textura por Quadro',
    description: 'Quantas texturas podem subir de resolucao em um unico quadro.',
  },
  decoration_resolution_shift: {
    tab: 'graphics',
    section: 'Texturas e Materiais',
    label: 'Reducao de Texturas Decorativas',
    description: 'Reduz texturas de decoracao por potencias de dois (0 = original, 2 = 1/4 da resolucao).',
  },
  ped_max_texture_quality: {
    tab: 'graphics',
    section: 'Texturas e Materiais',
    label: 'Limite de Textura de Personagens',
    description: 'Resolucao maxima aplicada a skins, roupas e NPCs.',
  },
  ped_prop_max_texture_quality: {
    tab: 'graphics',
    section: 'Texturas e Materiais',
    label: 'Limite de Textura de Acessorios',
    description: 'Resolucao maxima para chapeus, oculos e acessorios de personagens.',
  },
  vehicle_max_texture_quality: {
    tab: 'graphics',
    section: 'Texturas e Materiais',
    label: 'Limite de Textura de Veiculos',
    description: 'Resolucao maxima de pintura e pecas dos veiculos.',
  },
  weapon_max_texture_quality: {
    tab: 'graphics',
    section: 'Texturas e Materiais',
    label: 'Limite de Textura de Armas',
    description: 'Resolucao maxima das armas equipadas e no mundo.',
  },
  decal_quality: {
    tab: 'graphics',
    section: 'Texturas e Materiais',
    label: 'Qualidade de Decais',
    description: 'Qualidade e persistencia de marcas de tiro, pneu e sujeira em superficies.',
  },
  pom_quality: {
    tab: 'graphics',
    section: 'Texturas e Materiais',
    label: 'Mapeamento de Relevo (POM)',
    description: 'Qualidade de Parallax Occlusion Mapping em calcadas, tijolos e terreno.',
  },

  // Graficos e Mundo -> Agua e Fluidos
  water_quality: {
    tab: 'graphics',
    section: 'Agua e Fluidos',
    label: 'Qualidade Geral da Agua',
    description: 'Controla o detalhe geral de shaders e renderizacao da agua.',
  },
  water_lighting_quality: {
    tab: 'graphics',
    section: 'Agua e Fluidos',
    label: 'Iluminacao da Agua',
    description: 'Qualidade da iluminacao e refracao calculada dentro da agua.',
  },
  water_reflection_res_x: {
    tab: 'graphics',
    section: 'Agua e Fluidos',
    label: 'Largura do Reflexo na Agua',
    description: 'Resolucao horizontal da textura de reflexo sobre rios, mar e piscinas.',
  },
  water_reflection_res_y: {
    tab: 'graphics',
    section: 'Agua e Fluidos',
    label: 'Altura do Reflexo na Agua',
    description: 'Resolucao vertical da textura de reflexo na agua.',
  },
  water_reflection_ssr: {
    tab: 'graphics',
    section: 'Agua e Fluidos',
    label: 'Reflexos em Tela (SSR) na Agua',
    description: 'Ativa ou desativa reflexos screen-space adicionais sobre a superficie da agua.',
  },
  water_simulation_quality: {
    tab: 'graphics',
    section: 'Agua e Fluidos',
    label: 'Simulacao Fisica da Agua',
    description: 'Nivel da simulacao fisica de correnteza, barcos e interacoes.',
  },
  water_surface_wave_sim_quality: {
    tab: 'graphics',
    section: 'Agua e Fluidos',
    label: 'Simulacao de Ondas',
    description: 'Detalhe de calculo das ondas e marolas na superficie.',
  },
  water_tessellation_quality: {
    tab: 'graphics',
    section: 'Agua e Fluidos',
    label: 'Tesselacao da Agua',
    description: 'Subdivisao geometrica da malha da agua para relevo de ondas.',
  },
  deepsurface_quality: {
    tab: 'graphics',
    section: 'Agua e Fluidos',
    label: 'Deformacao de Terreno Mole',
    description: 'Qualidade de marcas e deformacao fisica na areia, lama e neve.',
  },

  // Graficos e Mundo -> Terreno, Vegetacao e Distancia
  draw_scale: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Escala de Distancia de Desenho',
    description: 'Ajusta ao vivo a distancia de objetos, grama e culling para aliviar CPU e GPU.',
  },
  lod_scale: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Distancia de Detalhe (LOD Objetos)',
    description: 'Multiplicador de distancia para troca de malhas detalhadas do cenario.',
  },
  grass_lod: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Distancia da Grama e Vegetacao',
    description: 'Escala de alcance em que a vegetacao rasteira e desenhada.',
  },
  tree_quality: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Qualidade de Arvores',
    description: 'Nivel de detalhe de galhos e copas das arvores.',
  },
  tree_tessellation_enabled: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Tesselacao de Arvores',
    description: 'Ativa subdivisao geometrica extra em troncos e arvores proximas.',
  },
  tessellation: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Tesselacao do Terreno',
    description: 'Nivel global de subdivisao geometrica em superficies e terreno.',
  },
  imposter_quality: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Qualidade de Impostors Distantes',
    description: 'Qualidade dos substitutos planos usados para construcoes e arvores ao longe.',
  },
  small_cull_threshold: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Corte de Objetos Pequenos',
    description: 'Tamanho minimo abaixo do qual pequenos objetos deixam de ser desenhados.',
  },
  vehicle_lod_bias: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Vies de Detalhe de Veiculos',
    description: 'Compensacao de distancia LOD aplicada especificamente a carros e motos.',
  },
  vehicle_hd_count: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Veiculos em Alta Definicao',
    description: 'Numero maximo de veiculos mantidos em geometria completa simultaneamente.',
  },
  tex_lod_scale_global: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Distancia de Textura (Global)',
    description: 'Escala de distancia de nitidez aplicada a todas as texturas.',
  },
  tex_lod_scale_hd: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Distancia de Textura (Modelos HD)',
    description: 'Distancia para modelos em alta definicao.',
  },
  tex_lod_scale_orphan_hd: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Distancia de Textura (HD Soltos)',
    description: 'Distancia de streaming para modelos HD sem pai associado.',
  },
  tex_lod_scale_buildings: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Distancia de Textura (Construcoes)',
    description: 'Distancia em que fachadas e predios carregam mips finos.',
  },
  tex_lod_scale_objects: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Distancia de Textura (Objetos)',
    description: 'Distancia de carregamento de texturas de objetos do cenario.',
  },
  tex_lod_scale_mat_high: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Distancia de Materiais Altos',
    description: 'Escala de distancia para materiais de alta complexidade.',
  },
  tex_lod_scale_mat_med: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Distancia de Materiais Medios',
    description: 'Escala de distancia para materiais de media complexidade.',
  },
  tex_lod_scale_mat_low: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Distancia de Materiais Baixos',
    description: 'Escala de distancia para materiais simples.',
  },
  tex_lod_scale_lod: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Distancia de Textura (LODs)',
    description: 'Distancia de transicao para texturas de modelos distantes.',
  },
  tex_lod_scale_slod1: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Distancia de Textura (Horizonte 1)',
    description: 'Distancia de streaming para blocos distantes nivel 1.',
  },
  tex_lod_scale_slod2: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Distancia de Textura (Horizonte 2)',
    description: 'Distancia de streaming para blocos distantes nivel 2.',
  },
  tex_lod_scale_slod3: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Distancia de Textura (Horizonte 3)',
    description: 'Distancia de streaming para blocos distantes nivel 3.',
  },
  tex_lod_scale_slod4: {
    tab: 'graphics',
    section: 'Terreno, Vegetacao e Distancia',
    label: 'Distancia de Textura (Horizonte 4)',
    description: 'Distancia de streaming para blocos distantes nivel 4.',
  },

  // Graficos e Mundo -> Sombras, Iluminacao e Ray Tracing
  bvh_quality: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Qualidade da Geometria RT (BVH)',
    description: 'Nivel de detalhe das estruturas de aceleracao de Ray Tracing.',
  },
  rt_directional_shadows: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Sombras Solares com Ray Tracing',
    description: 'Qualidade das sombras do sol tracadas por raios.',
  },
  rt_local_shadows: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Sombras Locais com Ray Tracing',
    description: 'Qualidade das sombras de postes, farois e lampadas via RT.',
  },
  rt_lod_light_shadows: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Sombras RT de Luzes Distantes',
    description: 'Ativa sombras com Ray Tracing para fontes de luz afastadas.',
  },
  rt_dynamic_shadows: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Sombras RT de Objetos Moveis',
    description: 'Calcula sombras RT para objetos e veiculos em movimento.',
  },
  global_illumination_quality: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Iluminacao Global (GI)',
    description: 'Qualidade do rebate indireto de luz no ambiente.',
  },
  lighting_quality: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Qualidade da Iluminacao',
    description: 'Nivel geral do sistema de luzes e sondas.',
  },
  directional_shadow_quality: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Qualidade das Sombras do Sol',
    description: 'Resolucao e nitidez dos mapas de sombra solares.',
  },
  local_shadow_quality: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Qualidade das Sombras Locais',
    description: 'Resolucao das sombras projetadas por lampadas e lanternas.',
  },
  directional_screen_space_shadow_quality: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Sombras Solares em Tela',
    description: 'Qualidade das sombras finas de contato em screen-space (0 a 3).',
  },
  shadow_soft_shadows: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Suavizacao de Sombras',
    description: 'Filtragem e penumbra aplicada as bordas das sombras.',
  },
  world_height_shadow_quality: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Sombras de Mapa de Altura',
    description: 'Sombras de longo alcance geradas pelo mapa de relevo do terreno (0 a 3).',
  },
  shadow_grass_shadows: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Sombras na Grama',
    description: 'Qualidade de auto-sombreamento da vegetacao rasteira.',
  },
  shadow_alpha_shadow_quality: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Sombras de Superficies Transparentes',
    description: 'Qualidade de sombras projetadas atraves de folhas, cercas e tecidos.',
  },
  shadow_alpha_tinted_shadows: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Sombras Coloridas por Vidro',
    description: 'Tinge sombras atraves de materiais semi-transparentes coloridos.',
  },
  shadow_long_shadows: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Sombras Longas (Amanhecer / Por do Sol)',
    description: 'Ativa extensao realista de sombras quando o sol esta baixo.',
  },
  shadow_particle_shadows: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Sombras de Particulas',
    description: 'Permite que fumaca e particulas recebam e projetem sombras.',
  },
  reflection_quality: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Qualidade de Reflexos',
    description: 'Resolucao e precisao dos reflexos em carros, vidros e poças.',
  },
  mirror_quality: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Qualidade de Espelhos',
    description: 'Detalhe de reflexos em espelhos e retrovisores.',
  },
  ssro_sample_count: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Amostras de Reflexo / Oclusao (SSRO)',
    description: 'Quantidade de amostras por pixel em reflexos e oclusao em tela (1 a 8).',
  },
  volumetrics_quality: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Neblina e Raios Volumetricos',
    description: 'Qualidade da neblina atmosferica e feixes de luz no ar.',
  },
  volumetrics_lighting_quality: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Iluminacao Volumetrica',
    description: 'Detalhe da interacao de luz dentro da neblina e fumaca.',
  },
  volumetrics_raymarch_resolution_unclamped: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Volumetria sem Limite de Resolucao',
    description: 'Executa o raymarch volumetrico em resolucao total (alto impacto na GPU).',
  },
  alpha_transmission: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Translucidez em Folhas e Tecidos',
    description: 'Simulacao de luz atravessando folhagens e tecidos finos.',
  },
  subsurface_scatter_quality: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Subsurface Scattering (Pele)',
    description: 'Qualidade de espalhamento de luz na pele humana e materiais organicos.',
  },
  timecycle_quality: {
    tab: 'graphics',
    section: 'Sombras, Iluminacao e Ray Tracing',
    label: 'Qualidade de Ciclo de Dia/Clima',
    description: 'Detalhe de transicoes atmosfericas e iluminacao por horario.',
  },

  // Graficos e Mundo -> Pos-Processamento e Mundo
  motion_blur: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Desfoque de Movimento (Motion Blur)',
    description: 'Aplica desfoque em movimentos rapidos de camera ou velocidade.',
  },
  motion_blur_limit: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Limite de Velocidade do Motion Blur',
    description: 'Controla o deslocamento maximo permitido no efeito de Motion Blur.',
  },
  motion_blur_scale: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Intensidade do Motion Blur',
    description: 'Multiplicador de forca aplicada ao Motion Blur.',
  },
  depth_of_field: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Profundidade de Campo (DoF)',
    description: 'Desfoque de fundo durante cutscenes, mira e dialogos. Desligado mantem tudo nitido.',
  },
  vignette: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Vinheta nas Bordas',
    description: 'Escurecimento suave dos cantos da tela no passe final.',
  },
  aim_vignette: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Vinheta ao Mirar / Correr',
    description: 'Escurecimento da tela ao mirar ou dirigir em alta velocidade.',
  },
  dark_edges: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Bordas Escuras na Tela',
    description: 'Gradiente escuro nas extremidades superior, inferior e laterais.',
  },
  heat_haze: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Distorcao de Calor',
    description: 'Ondulacoes de ar quente sobre asfalto, motores e fogo.',
  },
  lens_flares_screen_res_div_exponent: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Reducao de Reflexos de Lente',
    description: 'Divide a resolucao de Lens Flares por potencias de dois (0 = total, 4 = minimo).',
  },
  particle_quality: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Qualidade de Particulas',
    description: 'Detalhe de fumaca, faiscas, explosoes e respingos.',
  },
  crowd_density: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Densidade de Pedestres',
    description: 'Controla a quantidade de NPCs na rua para reduzir carga de CPU.',
  },
  traffic_density: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Densidade de Trafego',
    description: 'Controla a quantidade de veiculos circulando e estacionados.',
  },
  first_person: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Camera em Primeira Pessoa',
    description: 'Alterna para visao em primeira pessoa a pe e em veiculos (tambem F7 no jogo).',
  },
  damage_models_enabled: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Modelos de Dano e Deformacao',
    description: 'Ativa amassados e deformacao de lataria em veiculos e objetos.',
  },
  fur_display_quality: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Qualidade de Pelos e Tecidos',
    description: 'Qualidade visual de pelos em animais e roupas felpudas.',
  },
  hair_gpu_memory_budget: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Memoria de Cabelo na GPU',
    description: 'Orcamento dedicado aos fios de cabelo detalhados na placa de video.',
  },
  hair_simulation_quality: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Simulacao Fisica de Cabelos',
    description: 'Detalhe da movimentacao fisica dos fios de cabelo.',
  },
  graphics_quality_preset: {
    tab: 'graphics',
    section: 'Pos-Processamento e Mundo',
    label: 'Preset Interno da Engine',
    description: 'Indice numerico do preset grafico dentro do bloco do jogo (0 a 3).',
  },

  // Desempenho -> Motor, Filas e Sistema
  vrs_enabled: {
    tab: 'performance',
    section: 'Motor, Filas e Sistema',
    label: 'Variable Rate Shading (VRS)',
    description: 'Reduz custo de shading em areas com pouco detalhe sem perda visual perceptivel.',
  },
  async_compute_enabled: {
    tab: 'performance',
    section: 'Motor, Filas e Sistema',
    label: 'Async Compute (Fila Assincrona)',
    description: 'Permite que passes de computacao rodem em paralelo com a fila grafica.',
  },
  transfer_queues_enabled: {
    tab: 'performance',
    section: 'Motor, Filas e Sistema',
    label: 'Filas de Transferencia Dedicadas',
    description: 'Usa a fila DMA dedicada para copiar texturas e geometria com menos travamentos.',
  },
}

const CHOICE_TRANSLATIONS: Record<string, string> = {
  default: 'Padrao',
  off: 'Desligado',
  on: 'Ligado',
  low: 'Baixo',
  medium: 'Medio',
  high: 'Alto',
  ultra: 'Ultra',
  borderless: 'Sem Bordas (Tela Cheia)',
  windowed: 'Janela',
  dlss: 'NVIDIA DLSS',
  fsr: 'AMD FSR',
  xess: 'Intel XeSS',
  title: 'Upscaler do Jogo',
  native: 'Nativo (DLAA / 100%)',
  'ultra quality': 'Ultra Qualidade (77%)',
  quality: 'Qualidade (67%)',
  balanced: 'Equilibrado (58%)',
  performance: 'Desempenho (50%)',
  'ultra performance': 'Ultra Desempenho (33%)',
  rcas: 'AMD RCAS (Suave)',
  cas: 'AMD CAS (Contraste)',
  boost: 'Ligado + Boost',
  full: 'Completo (Padrao)',
  '1 level down': '-1 Nivel',
  '2 levels down': '-2 Niveis',
  '3 levels down': '-3 Niveis',
}

export function formatChoiceLabel(choice: string): string {
  const normalized = choice.trim().toLowerCase()
  return CHOICE_TRANSLATIONS[normalized] ?? choice
}

export interface ControlGroup {
  title: string
  actions: { key: string; label: string; description: string }[]
}

export const CONTROL_GROUPS: ControlGroup[] = [
  {
    title: 'Movimento e Corrida',
    actions: [
      { key: 'MoveUp', label: 'Andar para Frente / Acelerar', description: 'Move para frente a pe e acelera em veiculos.' },
      { key: 'MoveDown', label: 'Andar para Tras / Frear', description: 'Move para tras a pe e freia ou da re em veiculos.' },
      { key: 'MoveLeft', label: 'Mover para Esquerda', description: 'Deslocamento lateral ou curva a esquerda.' },
      { key: 'MoveRight', label: 'Mover para Direita', description: 'Deslocamento lateral ou curva a direita.' },
      { key: 'A', label: 'Correr / Confirmar (A)', description: 'Botao Xbox A: corrida, nado rapido e confirmar.' },
      { key: 'Sprint', label: 'Sprint Dedicado (Opcional)', description: 'Atalho dedicado extra seguindo o SprintMode escolhido.' },
      { key: 'X', label: 'Pular / Golpe (X)', description: 'Botao Xbox X: pular, escalar e combate corpo a corpo.' },
      { key: 'LS', label: 'Agachar / Buzina (LS)', description: 'Clique no analogico esquerdo: agachar ou buzinar.' },
      { key: 'Dive', label: 'Mergulhar (Nado)', description: 'Submergir diretamente enquanto nada na agua.' },
    ],
  },
  {
    title: 'Combate e Mira',
    actions: [
      { key: 'RT', label: 'Atirar / Gatilho Direito (RT)', description: 'Disparo de armas e comando principal.' },
      { key: 'LT', label: 'Mirar / Gatilho Esquerdo (LT)', description: 'Apontar arma em combate.' },
      { key: 'B', label: 'Recarregar / Voltar (B)', description: 'Recarrega a arma e cancela menus.' },
      { key: 'RB', label: 'Cobertura / Disparo no Carro (RB)', description: 'Entra em cobertura a pe e dispara no carro.' },
      { key: 'LB', label: 'Roda de Armas (LB)', description: 'Abre o seletor de armas e inventario.' },
      { key: 'Focus', label: 'Foco / Habilidade (LS+RS)', description: 'Atalho unico com CapsLock para ativar Foco.' },
      { key: 'SwitchShoulder', label: 'Trocar Ombro ao Mirar', description: 'Alterna o lado da camera sem pular.' },
      { key: 'QuickThrow', label: 'Arremesso Rapido', description: 'Lanca granadas ou detona explosivos rapidamente.' },
    ],
  },
  {
    title: 'Menus e Interacoes',
    actions: [
      { key: 'Y', label: 'Entrar / Sair do Veiculo (Y)', description: 'Interage com portas de carros, motos e barcos.' },
      { key: 'Menu', label: 'Menu de Pausa (Start)', description: 'Abre pausa ou mapa conforme o atalho configurado.' },
      { key: 'View', label: 'Alternar Camera / Mapa (View)', description: 'Troca distancia da camera ou abre mapa.' },
      { key: 'RS', label: 'Olhar para Tras (RS)', description: 'Vira a camera instantaneamente para tras.' },
    ],
  },
  {
    title: 'D-Pad e Atalhos Rapidos',
    actions: [
      { key: 'DpadUp', label: 'D-Pad Cima / Celular', description: 'Padrao 1 e Seta Cima.' },
      { key: 'DpadDown', label: 'D-Pad Baixo', description: 'Padrao 2 e Seta Baixo.' },
      { key: 'DpadLeft', label: 'D-Pad Esquerda', description: 'Padrao 3 e Seta Esquerda.' },
      { key: 'DpadRight', label: 'D-Pad Direita / Interagir', description: 'Padrao E, 4 e Seta Direita.' },
    ],
  },
  {
    title: 'Veiculos e Aeronaves',
    actions: [
      { key: 'Handbrake', label: 'Freio de Mao (Carros)', description: 'Aciona o freio de mao em veiculos terrestres.' },
      { key: 'Headlights', label: 'Farois do Veiculo', description: 'Liga ou alterna os farois sem agachar.' },
      { key: 'VehicleAim', label: 'Mira dentro do Veiculo', description: 'Mira e atira pelo carro ou barco sem frear.' },
      { key: 'AircraftYawLeft', label: 'Leme Esquerda (Aeronaves)', description: 'Gira o leme para a esquerda em avioes/helicopteros.' },
      { key: 'AircraftYawRight', label: 'Leme Direita (Aeronaves)', description: 'Gira o leme para a direita em avioes/helicopteros.' },
    ],
  },
  {
    title: 'Camera e Minigames',
    actions: [
      { key: 'RightStickMouse', label: 'Mouse como Analogico Direito', description: 'Segure para controlar minigames 360 graus no mouse.' },
      { key: 'LookUp', label: 'Analogico Direito Cima', description: 'Tecla alternativa para minigames.' },
      { key: 'LookDown', label: 'Analogico Direito Baixo', description: 'Tecla alternativa para minigames.' },
      { key: 'LookLeft', label: 'Analogico Direito Esquerda', description: 'Tecla alternativa para minigames.' },
      { key: 'LookRight', label: 'Analogico Direito Direita', description: 'Tecla alternativa para minigames.' },
    ],
  },
]

export interface PresetDefinition {
  id: 'optimize' | 'reset'
  title: string
  subtitle: string
  details: string
  launchPatch: Partial<Config['launch']>
  settingsPatch: Values
}

/// Nothing in the optimizer is a fixed profile: every value below is chosen
/// from the machine's own measured VRAM, RAM and core count, always leaning
/// to performance first and raising quality only where the hardware fits.
export function optimizeForHardware(hw: {
  gpu: string | null
  vramBytes: number | null
  cpu: string | null
  ramBytes: number | null
  logicalCores: number
}): PresetDefinition {
  const GIB = 1024 * 1024 * 1024
  const vramMb = Math.max(1, Math.round((hw.vramBytes ?? 4 * GIB) / (1024 * 1024)))
  const ramGb = Math.max(2, Math.round((hw.ramBytes ?? 16 * GIB) / GIB))
  const cores = Math.max(1, hw.logicalCores)
  const tier = vramMb < 6144 ? 0 : vramMb < 12288 ? 1 : 2
  const busy = ramGb >= 16 && cores >= 8
  const workers = Math.min(8, Math.max(4, Math.floor(cores / 2)))
  const resolutions = ['1280x720', '1920x1080', '2560x1440'] as const
  const settingsPatch: Values = {
    upscaler: 'dlss',
    upscaler_mode: ['balanced', 'quality', 'quality'][tier],
    upscaler_sharpening: ['off', '0.3', '0.2'][tier],
    frame_generation: 'off',
    reflex: ['off', 'on', 'on'][tier],
    sync_interval: 'default',
    texture_detail: ['2 levels down', 'full', 'full'][tier],
    draw_scale: ['80%', '100%', '100%'][tier],
    crowd_density: busy ? '85%' : '50%',
    traffic_density: busy ? '85%' : '50%',
    motion_blur: 'off',
    depth_of_field: 'off',
    heat_haze: 'off',
    vrs_enabled: 'on',
    bvh_quality: tier === 0 ? 'low' : 'default',
    texture_streaming_quality: tier === 0 ? 'low' : 'default',
    weapon_max_texture_quality: tier === 0 ? 'low' : 'default',
    timecycle_quality: tier === 0 ? 'low' : 'default',
    map_msaa: 'off',
    volumetrics_quality: ['low', 'medium', 'high'][tier],
    volumetrics_lighting_quality: tier === 0 ? 'low' : 'default',
    volumetrics_raymarch_resolution_unclamped: 'off',
    water_quality: ['low', 'medium', 'high'][tier],
    water_lighting_quality: tier === 0 ? 'low' : 'default',
    water_reflection_res_x: tier === 0 ? '256' : '512',
    water_reflection_res_y: tier === 0 ? '128' : '256',
    water_reflection_ssr: tier === 0 ? 'off' : 'on',
    water_simulation_quality: tier === 0 ? 'low' : 'default',
    water_surface_wave_sim_quality: tier === 0 ? 'low' : 'default',
    water_tessellation_quality: tier === 0 ? 'low' : 'default',
    reflection_quality: ['low', 'medium', 'high'][tier],
    mirror_quality: tier === 0 ? 'low' : 'default',
    ssro_sample_count: tier === 0 ? '1' : '2',
    directional_shadow_quality: ['low', 'medium', 'high'][tier],
    local_shadow_quality: 'low',
    shadow_soft_shadows: tier === 0 ? 'low' : 'default',
    shadow_grass_shadows: 'low',
    shadow_particle_shadows: tier === 0 ? 'off' : 'default',
    shadow_long_shadows: tier === 0 ? 'off' : 'default',
    shadow_alpha_shadow_quality: 'low',
    rt_directional_shadows: tier === 2 ? 'default' : 'low',
    rt_local_shadows: tier === 2 ? 'default' : 'low',
    rt_dynamic_shadows: tier === 2 ? 'on' : 'off',
    rt_lod_light_shadows: 'off',
    tessellation: 'low',
    tree_tessellation_enabled: 'off',
    pom_quality: tier === 0 ? 'low' : 'default',
    subsurface_scatter_quality: tier === 0 ? 'low' : 'default',
    deepsurface_quality: tier === 0 ? 'low' : 'default',
    hair_gpu_memory_budget: 'low',
    hair_simulation_quality: tier === 0 ? 'low' : 'default',
    fur_display_quality: tier === 0 ? 'low' : 'default',
    ped_max_texture_quality: tier === 0 ? 'low' : 'default',
    ped_prop_max_texture_quality: tier === 0 ? 'low' : 'default',
    vehicle_max_texture_quality: tier === 0 ? 'low' : 'default',
    vehicle_hd_count: '0',
    decoration_resolution_shift: '1',
    particle_quality: tier === 0 ? 'low' : 'default',
    decal_quality: tier === 0 ? 'low' : 'default',
    lens_flares_screen_res_div_exponent: '2',
    global_illumination_quality: tier === 0 ? 'low' : 'default',
    lighting_quality: 'default',
  }
  const launchPatch: Partial<Config['launch']> = {
    console: tier === 2 ? 'series-x' : 'series-s',
    resolution: resolutions[tier],
    rt: 'hardware',
    vsync: false,
    allowTearing: true,
    dlssPreset: 'E',
    streamBudget: tier === 0 ? 1024 : tier === 1 ? 2048 : null,
    keptMipsMb: tier === 0 ? 32 : tier === 1 ? 128 : null,
    subrenderWorkers: workers,
    useMfgUnlocker: false,
    lazyPipelines: true,
    submitAhead: false,
    thinPcores: false,
    fastEarlySend: true,
    compactTexBlocks: vramMb < 8192,
    quietHitchLog: true,
    placeableOnPc: vramMb < 8192,
  }
  return {
    id: 'optimize',
    title: 'Otimizado para seu PC',
    subtitle: `${hw.gpu ?? 'GPU nao detectada'} · ${Math.max(1, Math.round(vramMb / 1024))} GB VRAM · ${ramGb} GB RAM · ${cores} nucleos`,
    details: `Tudo calculado pelo hardware detectado, priorizando desempenho: ${resolutions[tier]} + DLSS ${tier === 0 ? 'Equilibrado' : 'Qualidade'}, Series ${tier === 2 ? 'X' : 'S'}, Ray Tracing por hardware${tier === 2 ? '' : ' (no minimo)'}, V-Sync/MSAA/motion blur desligados e ${workers} workers de streaming.`,
    launchPatch,
    settingsPatch,
  }
}

export const PERFORMANCE_PRESETS: PresetDefinition[] = [
  {
    id: 'reset',
    title: 'Restaurar Padrao Limpo',
    subtitle: 'Remove customizacoes graficas de settings.ini',
    details: 'Volta todas as configuracoes graficas para o estado padrao original do motor.',
    launchPatch: {
      console: 'series-s',
      resolution: 'default',
      rt: 'hardware',
      vsync: false,
      allowTearing: true,
      dlssVersion: 'newest',
      dlssPreset: 'default',
      dlssInt8: 'off',
      streamBudget: null,
      cardBudget: null,
      keptMipsMb: null,
      mipBias: null,
      useMfgUnlocker: true,
      lazyPipelines: false,
      asyncCompute: true,
      submitAhead: false,
      thinPcores: false,
      fastEarlySend: true,
      compactTexBlocks: true,
      quietHitchLog: true,
      placeableOnPc: false,
    },
    settingsPatch: {},
  },
]

export type RtQualityId = 'low' | 'medium' | 'default' | 'high'

export interface RtQualityLevel {
  value: RtQualityId
  label: string
  patch: Values
}

const RT_QUALITY_KEYS = [
  'bvh_quality',
  'rt_directional_shadows',
  'rt_local_shadows',
  'rt_dynamic_shadows',
  'rt_lod_light_shadows',
  'global_illumination_quality',
  'reflection_quality',
  'ssro_sample_count',
] as const

export const RT_QUALITY_LEVELS: RtQualityLevel[] = [
  {
    value: 'low',
    label: 'Minimo (Mais FPS)',
    patch: {
      bvh_quality: 'low',
      rt_directional_shadows: 'low',
      rt_local_shadows: 'low',
      rt_dynamic_shadows: 'off',
      rt_lod_light_shadows: 'off',
      global_illumination_quality: 'low',
      reflection_quality: 'low',
      ssro_sample_count: '1',
    },
  },
  {
    value: 'medium',
    label: 'Medio (Equilibrado)',
    patch: {
      bvh_quality: 'medium',
      rt_directional_shadows: 'medium',
      rt_local_shadows: 'medium',
      rt_dynamic_shadows: 'off',
      rt_lod_light_shadows: 'off',
      global_illumination_quality: 'medium',
      reflection_quality: 'medium',
      ssro_sample_count: '2',
    },
  },
  {
    value: 'default',
    label: 'Padrao do Console',
    patch: Object.fromEntries(RT_QUALITY_KEYS.map((key) => [key, 'default'])),
  },
  {
    value: 'high',
    label: 'Alto (Qualidade)',
    patch: {
      bvh_quality: 'high',
      rt_directional_shadows: 'high',
      rt_local_shadows: 'high',
      rt_dynamic_shadows: 'on',
      rt_lod_light_shadows: 'on',
      global_illumination_quality: 'high',
      reflection_quality: 'high',
      ssro_sample_count: '4',
    },
  },
]

export function detectRtQuality(values: Values): RtQualityId | 'custom' {
  for (const level of RT_QUALITY_LEVELS) {
    const matches = RT_QUALITY_KEYS.every((key) => (values[key] ?? 'default') === level.patch[key])
    if (matches) return level.value
  }
  return 'custom'
}

export function rtQualityPatch(id: RtQualityId): Values {
  const found = RT_QUALITY_LEVELS.find((level) => level.value === id)
  return found ? { ...found.patch } : Object.fromEntries(RT_QUALITY_KEYS.map((key) => [key, 'default']))
}
