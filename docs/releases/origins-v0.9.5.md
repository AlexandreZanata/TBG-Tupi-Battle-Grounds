# TBG Origins 0.9.5 — Fronteira Viva e Arena Ancestral

As regiões da fronteira deixam de parecer um tabuleiro vazio e ganham relevo, horizontes e
vegetação própria de cada bioma. Uma nova região, a Arena Ancestral, recebe duelos e lutas em
grupo sem crime e sem perdas. A Cidade dos Bandidos vira uma fortaleza das três organizações.

- **Biomas vivos e horizontes.** O chão tem relevo suave, coerente com o que você pisa. Ao
  longe há serras, mesas e colinas próprias de cada bioma, e a vista termina em bordas naturais.
  Desertos, gelo e cinzas ganharam atmosfera própria. As passagens continuam abertas, e água,
  praças, plataformas e estradas continuam planas.
- **28 plantas, rochas e grupos distantes novos:** capins, troncos secos, efedras, cicadáceas,
  palmeiras, coníferas com neve, urzes geladas, arbustos de espinhos, troncos caídos, mesas,
  chaminés de pedra, basalto, cinza vulcânica e rochas com neve.
- **Arena Ancestral (região 15).** Vá pela estrada que sai da Bacia Ribeirinha.
  - Peça para entrar na areia e lute em duelo (quatro raias), em combate livre ou em grupo de até
    5 por lado, sempre por desafio aceito.
  - Dentro da arena não há crime, desgaste nem morte. A vida é guardada na entrada e devolvida
    na saída, e quem é nocauteado volta ao ponto de preparação.
  - Fugitivos e quem está em combate não entram, e sair da areia no meio da luta conta como
    derrota.
  - Lutar não dá experiência, saque nem moedas. As vitórias contam no seu histórico e numa
    cadeia opcional de 5 missões com o título Combatente da Arena.
  - O coliseu tem plateia, guardiões, tratadores, Mestre da Arena, Instrutor e Organizador de
    Duelos.
- **Cidade dos Bandidos fortificada.** Quartéis com paliçada, torre de vigia e portaria para a
  Garra de Cinza, o Dente de Ferro e a Coroa de Geada, e ruas com carroças e ruínas.
- **Vida na beira da estrada.** Manadas nas cinco Florestas da Trilha, com uma missão nova.
  Lagartixas, lêmingues e argentávis aparecem nos desertos e nas terras queimadas, só como
  ambiente.
- **Notebooks com vídeo Intel.** Contra o travamento da GPU cerca de 9 segundos após entrar no
  mundo, relatado na 0.9.4.2 em vídeo Intel integrado, o chão sem tingimento de bioma volta a usar
  o shader da 0.9.3, e o vídeo Intel integrado usa um caminho de desenho seguro no Windows e no
  Linux. O jogo e o lançador agora gravam `game.log` e `launcher.log` em
  `%APPDATA%\tbg-origins\logs` (no Linux, em `~/.local/state/tbg-origins/logs`), inclusive quando
  o jogo fecha com erro.

Living Biomes, Infinite Horizons and the Ancestral Arena (ADR-0068, ADR-0069, ADR-0070):

- **Landscapes:** relief that matches collision, near, mid and far layers, natural borders and
  per-biome atmosphere.
- **Assets:** 28 new Asset Factory plants and rocks, and 55 coliseum and outlaw kit pieces.
- **Bandit City:** fortified quarters for the three organizations.
- **Ancestral Arena:** a new Green region reached by road from River Basin.
  - Requested entry, then duels, a free field and group bouts of up to five a side, all by
    accepted challenge.
  - No crime, wear, death or rewards; held health returns on exit. Fugitives and fighters in
    combat cannot enter, and leaving mid-bout forfeits.
  - Five optional quests and a title.
- **Fauna:** roadside herds and client-only ambient animals. Six new hunting units (seven
  species, the mammoth with its alpha) wait for reviewed models.
- **Intel integrated graphics:** untinted ground compiles the 0.9.3 terrain fragment again (the
  0.9.4.2 GPU hang class reproduced from that fragment on an Intel Gen12 iGPU), Intel iGPUs draw
  directly and cluster lights on the CPU on every OS (`TBG_ORIGINS_GPU_SAFE=on|off`), and the
  game and launcher keep a session log with crashes.

World protocol moves to **1.34**, catalog revision **31**, backend manifest **17** and database
migrations to **1022** (additive). Server and client must be updated together; the release
installer rebinds the catalog with the new content first.

Owner report: [Seamless Frontier 2/2](../phases/SEAMLESS-FRONTIER-02-REPORT.md).

[Game and downloads](https://tupibg.com/)
