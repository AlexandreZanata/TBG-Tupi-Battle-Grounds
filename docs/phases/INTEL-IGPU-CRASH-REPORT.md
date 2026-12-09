# Notebook Intel sem placa de vídeo: o jogo trava e fecha — Relatório (2026-12-09)

**Branch** — `fix/origins-intel-igpu-compat`, sobre `29c9ad9d` (a versão 0.9.4.2). Commit
local, sem release e sem implantação até a revisão.

**Estado** — A causa exata ainda não está confirmada; o que mudou é que agora há dois relatos
independentes de travamento da GPU Intel e uma suspeita principal. A correção desliga, nos vídeos
Intel integrados, os dois caminhos de desenho mais expostos a defeitos de driver (chamadas
indiretas e agrupamento de luzes na GPU) e grava um arquivo de log, para que a próxima falha
mostre o motivo. Evidência, em inglês:
[investigação e validação](../evidence/ORIGINS-INTEL-IGPU-CRASH-2026-12-08.md).

## O que aconteceu

1. **Windows (2026-12-08).** Notebook Positivo, i5 de 12ª geração, vídeo Intel integrado: a
   0.9.4.2 abriu, congelou e fechou. A Intel tem um defeito aberto no driver de Windows para
   esses vídeos: desenhar com "chamadas indiretas" trava a placa (artigo 000102979, sem correção
   publicada). O Bevy desenha assim quando a placa diz que aguenta, e fecha o jogo quando a placa
   é reiniciada.
2. **Ubuntu (2026-12-09).** Notebook i5-1135G7 com Iris Xe (Tiger Lake), Ubuntu 26.04, GNOME 50,
   Wayland: **6 travamentos em 6 execuções**, sempre cerca de 9 segundos depois de entrar no
   mundo. O código do kernel i915 é `12:1:85dffdfb`. O perfil **Baixo** foi testado (FXAA,
   escala 0.6, sombra 1024) e travou igual: não é configuração gráfica alta demais.
3. Nesta estação de trabalho, com outro Intel integrado (Raptor Lake-P, Linux), o kernel já
   registrou em dezembro 12 reinicializações de contexto da GPU pelo mesmo processo do jogo
   (`tbg-world-client`), embora a 0.9.4.2 tenha rodado sem travar nos testes de 2026-12-08.

## O que foi descartado

- **Configuração gráfica.** Baixo e Médio travam; o Low reduz antialiasing, escala e sombra.
- **Versão anterior.** A 0.9.3 rodava bem na mesma pessoa, mas o pacote dela não está mais no
  computador (o instalador apagou; sobrou só a 0.8.2).

## O que foi testado aqui (2026-12-08)

- A 0.9.4.2 instalada, no Intel integrado desta estação (Raptor Lake-P, Mesa ANV), com servidor
  local: lobby, entrada no mundo, perfis Baixo e Médio, 1366×768 com escala 100% e 125%. Nenhum
  travamento. Memória: 2,9 GB de RAM e 2,8 GB de vídeo; 22 GB sobram.
- Entre a 0.9.4.1 e a 0.9.4.2 não mudou nenhum shader, textura, modelo ou configuração gráfica;
  só a câmera nova. O grande aumento de texturas e de cidade veio na 0.9.3.1.

## A correção

1. **Vídeo Intel integrado usa o caminho seguro.** Ao abrir, o jogo detecta a placa:
   - as câmeras desenham os lotes de malha diretamente, sem chamadas indiretas (a imagem é a
     mesma; os dados continuam sendo montados na GPU e a seleção de objetos fica na CPU);
   - as luzes são agrupadas pela CPU (o caminho alternativo oficial do Bevy), então a GPU não
     grava os passes de *cluster* em raster nem em computação.
   Antes isso valia só para Intel integrado no Windows; agora vale em qualquer sistema, porque o
   travamento também foi relatado no Ubuntu. Para testar em qualquer máquina:
   `TBG_ORIGINS_GPU_SAFE=on` (força o caminho seguro) ou `off` (força o caminho rápido).
2. **Arquivo de log.** O lobby grava `launcher.log` e o jogo grava `game.log`. A sessão anterior
   fica guardada como `*.previous.log`, e um fechamento por erro registra a mensagem e o ponto do
   código.
   - Windows: `%APPDATA%\tbg-origins\logs`, a mesma pasta do `settings.json`.
   - Linux: `~/.local/state/tbg-origins/logs`.
3. O relatório e a lista de suspeitas foram atualizados: GPU clustering e chamadas indiretas
   ficam cobertos pelo caminho seguro; os shaders dos assets novos continuam como possibilidade,
   e o log da próxima falha vai mostrar o erro do wgpu (`DeviceLost`, `RenderError`, `panicked`).

Verificado aqui, no Linux com o vídeo Intel: forçando o caminho seguro, o jogo desenha a mesma
cena sem nenhum erro; o log é gravado; um fechamento por erro real ficou registrado com a
mensagem e o ponto do código; os testes novos passam.

## O que pedir a quem joga

1. Instalar a próxima versão (0.9.4.3) e jogar até travar.
2. Enviar a pasta de logs inteira (`~/.local/state/tbg-origins/logs` no Linux,
   `%APPDATA%\tbg-origins\logs` no Windows).
3. No Linux, o resultado de `journalctl -k | grep -i "GPU HANG\|context reset"` no horário da
   falha, e a versão do driver (`glxinfo -B` ou `vulkaninfo --summary`).

## Para decidir

- Publicar como 0.9.4.3 (cliente apenas, sem mudança no servidor).
- O perfil automático dá **Médio** a todo Iris Xe. O Baixo também travou, então mudar o perfil não
  resolve; o caminho seguro é o que muda o desenho.
- O custo de FPS do caminho seguro em Intel ainda não foi medido. Se ficar alto, dá para
  restringi-lo depois que o log confirmar qual dos dois caminhos era o culpado.

## O que não foi verificado

- Nada rodou na máquina que travou (Ubuntu/Iris Xe Tiger Lake): o acesso é pelos relatos.
- Nada rodou no Windows: o equipamento de testes com Windows não existe mais nesta máquina.
- Qual dos dois caminhos (chamadas indiretas ou GPU clustering) causa o travamento. O log da
  próxima falha e a comparação `TBG_ORIGINS_GPU_SAFE=on|off` na máquina afetada respondem isso.
- O efeito no FPS do caminho seguro em Intel.
