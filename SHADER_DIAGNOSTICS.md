# Exportar shaders para análise de desempenho

O launcher pode salvar, para hashes selecionados, o container DXIL recebido do jogo (`.cdxil`), o código GFX10 original desmontado em assembly SP3 (`.gfx10.s`), o DXIL traduzido pelo projeto (`.dxil`) e um resumo `.txt`. A opção é desligada por padrão.

No PowerShell, feche o jogo, defina as variáveis e abra o launcher:

```powershell
cd "C:\Users\Kevin\Documents\JOGOS\APEX V1"
$env:LARP_CARD_TIMES = '1'
$env:LARP_SHADER_SAVE = 'C:\Users\Kevin\Downloads\APEX-shader-diagnostico'
$env:LARP_SHADER_SAVE_HASHES = '776d835da5ffa646,87df99711607dd60,915ed81ea580a276,be6ce5d849d51127,922e1d0ee1e19a85'
.\apex-launcher.exe
```

Carregue um save e jogue alguns minutos na mesma área pesada usada no teste anterior. O launcher gravará somente os shaders que forem traduzidos durante essa sessão e que estejam na lista. Os arquivos ficam em `C:\Users\Kevin\Downloads\APEX-shader-diagnostico`. Envie os `.gfx10.s`, `.dxil`, `.txt` gerados e o log dessa mesma sessão. O `.gfx10.s` é o assembly da GPU de origem, desmontado pelo próprio tradutor do projeto.

`LARP_CARD_TIMES=1` registra os tempos por tipo de trabalho na GPU. `LARP_SHADER_SAVE` define a pasta de saída. `LARP_SHADER_SAVE_HASHES` limita a exportação; se essa última variável for omitida, o launcher salva todos os shaders traduzidos, o que pode gerar muitos arquivos.

Para encerrar o PowerShell sem as opções de diagnóstico, use:

```powershell
Remove-Item Env:LARP_CARD_TIMES, Env:LARP_SHADER_SAVE, Env:LARP_SHADER_SAVE_HASHES -ErrorAction SilentlyContinue
```
