# Apex Launcher — Otimizações

**Apex Launcher** (`apex-launcher.exe` + `apex-core.exe`) é um launcher de compatibilidade standalone para Windows x64. Este repositório não contém arquivos do jogo: forneça sua própria cópia do executável e use a aba **Runtimes** para baixar runtimes externos verificados.

## Detecção de hardware e otimização automática

A aba **Desempenho** identifica o seu PC automaticamente e otimiza com um clique:

- **Detecção automática por PC:** placa de vídeo e VRAM (DXGI, adaptador de alto desempenho), nome do processador (registro do Windows), memória RAM (`GlobalMemoryStatusEx`), núcleos lógicos e versão do Windows.
- **"Seu PC":** painel com o hardware detectado (GPU, VRAM, CPU, RAM e sistema).
- **"Otimizar para seu PC":** calcula **todas** as configurações do motor a partir do hardware detectado — nada vem de perfil fixo.
- **"Restaurar Padrão Limpo":** volta todas as configurações gráficas ao estado original do motor.

## Notebooks com placa híbrida (RTX + integrada)

No **Jogar** e no **Preparar Shaders**, o launcher grava a preferência de GPU do Windows (`GpuPreference=2;`, alto desempenho) para o executável do runtime e do jogo em `HKCU\SOFTWARE\Microsoft\DirectX\UserGpuPreferences`, garantindo que o jogo rode na RTX e não na integrada. Só escreve quando há mais de um adaptador (notebooks híbridos) e nunca sobrescreve uma preferência que você já definiu nas Configurações Gráficas do Windows.

## Caminhos rápidos do motor (ligados por padrão)

Três rotas de desempenho do motor, neutras em qualidade visual, agora vêm ativas de fábrica:

| Caminho | O que faz | Ganho |
|---|---|---|
| `LARP_OPT_RELEASE_HELD` | Passes de fila que não esperam por outro não ficam mais presos em lock | **+4,1 FPS mediano** (+6,5 em cenas de 500–2000 draws; benchmark A/B em Ryzen 5 7600 + RTX 3070) |
| `LARP_HEAP_DIRECT` | Dados do heap gráfico escritos direto na VRAM mapeada pela CPU (GPU upload heap), sem cópia pela fila e sem espera | Corta as esperas de submissão |
| `LARP_OBJECT_DIRECT` | Cópias de objetos (buffers) gravadas in place no fechamento da trava, substituindo uploads na fila de cópia | Menos uploads na fila |

- Requisito do caminho direto: Windows 11 24H2+ com large BAR; sem suporte, o motor **volta sozinho** ao caminho antigo.
- Kill-switches individuais preservados: `LARP_OPT_RELEASE_HELD=0`, `LARP_HEAP_DIRECT=0` ou `LARP_OBJECT_DIRECT=0`.

## Licença

GPL-3.0 ou superior ([LICENSE](LICENSE)). Atribuições de código aberto em [NOTICE](NOTICE) (`skuza-oss/vodka` e `Androtim/MiniXS`).
