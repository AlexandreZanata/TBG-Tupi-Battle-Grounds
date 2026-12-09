# Notebook Intel sem placa de vídeo: o jogo trava e fecha — Relatório (2026-12-08)

**Branch** — `fix/origins-intel-igpu-indirect-draws`, sobre `29c9ad9d` (a versão 0.9.4.2). Commit
local, sem push, sem release e sem implantação.

**Estado** — A causa não pôde ser confirmada aqui: o problema não acontece no Linux com placa Intel
integrada, e esta máquina não tem Windows. A causa mais provável é um defeito conhecido do driver
Intel para Windows. A correção desvia desse defeito e passa a gravar um arquivo de log, para que a
próxima falha mostre o motivo. Evidência, em inglês:
[investigação e validação](../evidence/ORIGINS-INTEL-IGPU-CRASH-2026-12-08.md).

## O que aconteceu, provavelmente

1. O notebook do seu amigo (Positivo, i5 de 12ª geração) usa o vídeo integrado Intel (Iris Xe ou
   UHD). Considerei Windows 11, que é o sistema de fábrica da Positivo.
2. A Intel tem um defeito aberto no driver de Windows para esses vídeos integrados: desenhar com
   "chamadas indiretas" trava a placa, e o Windows a reinicia (artigo de suporte Intel 000102979,
   sem correção publicada). O motor do jogo (Bevy) desenha tudo assim quando a placa diz que
   aguenta.
3. Quando a placa é reiniciada, o Bevy fecha o jogo. Para o jogador: a tela congela por uns
   segundos e o jogo fecha. A janela preta do console, único lugar onde o erro aparecia, fecha
   junto, então nada ficava salvo.

O que isso ainda não explica: a mesma forma de desenhar já existia nas versões anteriores. Uma
atualização do driver pelo Windows Update, ou mais coisas na tela (a cidade cresceu na 0.9.3.1 e a
câmera nova da 0.9.4.2 mostra mais longe) explicariam. Nada disso está confirmado.

## O que foi testado aqui

- A 0.9.4.2 instalada, no vídeo Intel desta máquina (mesma geração), com servidor local: lobby,
  entrada no mundo, perfis Baixo e Médio, tela 1366×768 com escala 100% e 125%. Nenhum
  travamento. Memória: 2,9 GB de RAM e 2,8 GB de vídeo; 22 GB sobram.
- Entre a 0.9.4.1 e a 0.9.4.2 não mudou nenhum shader, textura, modelo ou configuração gráfica; só
  a câmera nova. O grande aumento de texturas e de cidade veio na 0.9.3.1.

## A correção (commit local)

1. **Vídeo Intel integrado no Windows desenha sem chamadas indiretas.** O jogo detecta a placa ao
   abrir e escolhe o caminho direto: a imagem é a mesma. Só vale para Intel integrado no Windows.
   Para testar em qualquer máquina: variável `TBG_ORIGINS_INDIRECT_DRAWS=off`.
2. **Arquivo de log.** O lobby grava `launcher.log` e o jogo grava `game.log`. A sessão anterior
   fica guardada como `*.previous.log`, e um fechamento por erro registra a mensagem e o ponto do
   código.
   - Windows: `%APPDATA%\tbg-origins\logs`, a mesma pasta do `settings.json`.
   - Linux: `~/.local/state/tbg-origins/logs`.

Verificado aqui, no Linux com o vídeo Intel: forçando o caminho direto, o jogo desenha a mesma cena
sem nenhum erro; o log é gravado; um fechamento por erro real ficou registrado com a mensagem e o
ponto do código; os 10 testes novos passam.

## O que pedir ao seu amigo

1. Versão do Windows (`Configurações > Sistema > Sobre`), modelo do notebook e o nome do vídeo no
   Gerenciador de Tarefas (`Desempenho > GPU`: "Intel(R) Iris(R) Xe Graphics" ou "Intel(R) UHD
   Graphics") com a versão do driver (`Gerenciador de Dispositivos > Adaptadores de vídeo >
   Propriedades > Driver`).
2. Em que momento fecha: no lobby, ao clicar em Jogar, ou já dentro do mundo, e quanto tempo depois.
3. Se abrir o `cmd` na pasta do jogo e rodar `bin\tbg-world-client.exe --launcher`, o console fica
   aberto depois do fechamento: uma foto das últimas linhas mostra o erro (procure `DeviceLost`,
   `RenderError` ou `panicked`). Isso já funciona na 0.9.4.2, sem nenhuma correção.
4. Se ele aceitar um teste já com esta correção: a pasta `%APPDATA%\tbg-origins\logs` inteira depois
   da falha.
5. Visualizador de Eventos do Windows, em `Logs do Windows > Sistema`, no horário da falha: um aviso
   da fonte `Display` (evento 4101, "o driver de vídeo igfx parou de responder e se recuperou")
   confirma a reinicialização da placa.

## Para decidir

- Publicar esta correção como 0.9.4.3 (cliente apenas, sem mudança no servidor) e pedir ao seu amigo
  que teste e envie os logs.
- O perfil automático dá **Médio** a todo Iris Xe no Windows, e o Médio nunca foi medido em Intel.
  Posso mudar para **Baixo** se você quiser mais margem nesses notebooks.

## O que não foi verificado

- Nada rodou no Windows: o equipamento de testes com Windows não existe mais nesta máquina.
- O efeito no FPS do caminho direto em Intel no Windows.
