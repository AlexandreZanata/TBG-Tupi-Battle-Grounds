# TBG Origins 0.9.4.1 — Crônicas da Fronteira

**0.9.4.1 é a primeira versão das Crônicas que o servidor consegue implantar.** A 0.9.4 foi construída, mas o instalador do servidor não conseguiu ler o conteúdo da versão anterior para migrar o banco, então ela nunca foi implantada nem oferecida aos jogadores. Esta versão corrige o carregador de conteúdo e traz exatamente o mesmo jogo.

Release 0.9.4 was built but never deployed or offered: the server installer could not read the previous release's content bundle. 0.9.4.1 fixes the content loader and ships the same game.

Sistema completo de missões, campanha, tutorial e navegação guiada. Quem cria um personagem novo agora começa na Cidade dos Iniciantes, conversa com o Aruan, Mestre dos Aprendizes, e segue uma campanha de sete capítulos até os Colossos, com o Rastro Ancestral apontando o caminho.

Chronicles of the Frontier adds a server-authoritative quest system on top of the existing Tupi Coins economy (PR #194):

- **Campaign and tutorial:** new characters start in Beginners' City with their first quest already accepted. Existing explorers are never moved or re-onboarded; the campaign waits for them in the journal and at the NPCs. 167 bilingual (pt-BR and en-US) quest definitions: 95 main quests across seven chapters, 47 side quests, 24 daily and weekly contract templates and one prepared for a later release, with NPC trust, titles and survey charts as rewards. No quest pays experience.
- **Journal and guidance:** the *Crônicas da Fronteira* journal on `T`, a quest tracker in first and third person, per-explorer NPC markers on the world and the map, a reusable NPC dialogue and the Ancestral Trail footprints (`Y`) to the tracked objective. The route is computed on the client and never sent over the network.
- **Authority:** the client sends intents and never progress or rewards. Claims commit coins, items, trust, charts and titles in one transaction and pay once; contract countdowns follow the server clock.
- **Performance:** the engine no longer deep-copies the content catalog on each operation. The 1,000-player capacity benchmark now measures a p95 of 5.1 ms in release against 11.8 ms before this release.

World protocol moves to **1.33**, catalog revision **30** and database migrations to **1021** (additive). Server and client must be updated together; the release installer rebinds the catalog with the new content first.

[Game and downloads](https://tupibg.com/)
