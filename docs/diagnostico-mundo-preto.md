# Diagnóstico: mundo preto (pipelines recusados)

Branch de diagnóstico. Não altera o comportamento do runtime: acrescenta dois
avisos no log na primeira vez que um pipeline é recusado.

## Sintoma

Menu e HUD desenham; o mundo carrega preto.

## O que o log mostra

- 40.248 recusas de pipeline de mesh e 13.998 de pipeline vertex+pixel, todas
  `Parâmetro incorreto. (0x80070057)` (E_INVALIDARG), em 8.622 hashes de shader
  distintos.
- 1.050 retentativas sem o estágio "rectangle geometry" também recusadas.
- 96 shaders substitutos carregados; algumas substituições recusadas por
  ligarem em `t253 space1` enquanto o host declara `t space1 [252]`.

## O que este build acrescenta

Na primeira recusa de pipeline, o log passa a trazer:

- `pipeline refused: the root signature the host declares` — cada parâmetro da
  root signature: tipo, registrador, space e visibilidade.
- `pipeline refused: what the stage declares` — por estágio: user data, root
  CBVs/SRVs/UAVs, flat tables, promo CBVs, views estáticas e half views.

Com as duas linhas dá para dizer qual bind o shader declara e a root signature
não cobre (ou o contrário), sem depender da camada de depuração do D3D12.

## Como usar

1. Baixe o artefato `apex-launcher-win64` desta execução.
2. Rode uma vez até o mundo carregar.
3. Envie as linhas que começam com `pipeline refused:` — são duas por recusa, só
   na primeira.
