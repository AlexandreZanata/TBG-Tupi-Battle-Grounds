# Notebook Intel sem placa de vídeo: o jogo trava e fecha — Relatório (2026-12-09)

**Branch:** `fix/origins-intel-igpu-compat` (PR #199), integrado à versão **0.9.5** junto com o
Seamless Frontier (PR #200).

**Estado:** o travamento do Linux foi reproduzido nesta estação, com o mesmo tipo de código do
kernel. A causa está no shader do chão (terreno), não nos caminhos de desenho que o PR #199
desligava. A 0.9.5 volta a compilar, no chão sem tingimento de bioma (Cidade dos Exploradores e
Fronteira), exatamente o shader da 0.9.3, que rodava no notebook afetado. Isso não foi testado
nesse notebook. A evidência, em inglês, está em
[investigação e validação](../evidence/ORIGINS-INTEL-IGPU-CRASH-2026-12-08.md), seção 9.

## O que aconteceu

1. **Windows (2026-12-08).** Notebook Positivo, i5 de 12ª geração, vídeo Intel integrado: a
   0.9.4.2 abriu, congelou e fechou. A Intel tem um defeito aberto no driver de Windows para esses
   vídeos: desenhar com "chamadas indiretas" trava a placa (artigo 000102979).
2. **Ubuntu (2026-12-09).** Notebook i5-1135G7 com Iris Xe (Tiger Lake), Ubuntu 26.04, GNOME 50,
   Wayland: **6 travamentos em 6 execuções**, sempre cerca de 9 segundos depois de entrar no mundo,
   código do kernel `12:1:85dffdfb`, inclusive no perfil Baixo. A 0.9.3 rodava nesse notebook.

## O que foi descoberto aqui

- Nesta estação, o vídeo Intel (Raptor Lake-P, mesma família Gen12 do Iris Xe) roda a 0.9.4.2 sem
  travar. Mas uma mudança pequena no shader do chão, que faz a mesma conta em outra ordem, trava a
  GPU **em toda execução**. O código é `12:1:85dffffb`, a um dígito do relatado, e o travamento
  vem quando o chão aparece, 9 a 11 segundos após abrir. É o mesmo tipo de travamento.
- **O caminho seguro do PR #199 não impede esse travamento.** Desenho direto e agrupamento de luzes
  na CPU travaram igual. Também não resolveram as chaves de depuração do driver Intel, a remoção
  dos vetores indexados nem a troca do tipo de amostragem de textura. O defeito está no compilador
  de shaders da Intel (Mesa): mudanças pequenas no shader do chão alternam entre funcionar e
  travar.
- As 12 reinicializações de GPU registradas aqui em 04–05/12 vieram de experimentos de shader de
  outra sessão de desempenho, não de uma versão publicada. O relatório anterior as contava como
  confirmação; isso foi corrigido.
- Entre a 0.9.3 (que rodava no notebook) e a 0.9.4.2, o shader do chão mudou só num ponto: o
  tingimento de bioma dos desertos. Bevy, wgpu e naga são os mesmos.

## A correção na 0.9.5

1. **O chão sem tingimento usa o shader da 0.9.3.** O bloco de tingimento só é compilado nos três
   materiais tingidos (Deserto de Areia, Deserto Gelado e Terras Queimadas). Na Cidade dos Exploradores e na Fronteira, o shader compilado
   volta a ser o da 0.9.3. As cores não mudam: o chão sem tingimento já pulava esse bloco, e os
   tingidos sempre o usavam.
2. **Caminho seguro em vídeo Intel integrado (PR #199).** Em qualquer sistema, desenho direto sem
   chamadas indiretas (contorna o defeito documentado do Windows) e luzes agrupadas pela CPU.
   Nesta estação, no perfil Baixo, ele foi igual ou mais rápido nas três comparações (por exemplo,
   13,6 contra 16,3 ms por quadro). Para testar: `TBG_ORIGINS_GPU_SAFE=on` ou `off`.
3. **Arquivo de log (PR #198).** `game.log` e `launcher.log` em `~/.local/state/tbg-origins/logs`
   (Linux) e `%APPDATA%\tbg-origins\logs` (Windows), com a sessão anterior guardada.

Verificado aqui, no vídeo Intel com o cliente da 0.9.5: Cidade dos Exploradores (3 execuções) e
Deserto de Areia (2 execuções), com o caminho seguro ligado e desligado, sem nenhum travamento. O
deserto mantém a mesma cor de antes.

## O que pedir a quem joga

1. Instalar a 0.9.5 e jogar, começando pela Cidade dos Exploradores.
2. Se travar: enviar a pasta de logs, a região em que estava e o resultado de
   `journalctl -k | grep -i "GPU HANG"` (o código `ecode`).
3. Se travar só nos desertos (Deserto de Areia, Deserto Gelado, Terras Queimadas), isso indica o
   bloco de tingimento, que esse notebook nunca rodou.

## Não verificado

- Nada rodou no notebook afetado nem no Windows.
- O defeito exato do driver Intel não foi isolado. A variante que trava aqui serve para relatar o
  problema ao projeto Mesa.
- Uma versão reorganizada do shader do chão rodou 2,7 ms mais rápido aqui (execuções únicas). Ela
  fica como candidata de desempenho, porque afasta o shader do formato da 0.9.3.
