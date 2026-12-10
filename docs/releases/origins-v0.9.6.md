# TBG Origins 0.9.6 — Trinta espécies pré-históricas

A fronteira ganha trinta animais novos da América do Sul, cada um no lugar onde viveria: dos
pequenos roedores e dinossauros das Florestas da Trilha aos gigantes das Terras Altas, do deserto
de gelo e das terras queimadas. O login no Windows passa a dizer o motivo real quando falha.

- **30 espécies novas, em dez regiões.** Todas são autoritativas: o servidor decide posição,
  combate, experiência e saque.
  - **Florestas da Trilha:** Protipotério, Ubirajara, Chilessauro e Noassauro na primeira;
    Talenkauen, Protócion e Boriena na segunda; Hipídion, Macrauquênia, Unenlágia e Tilacosmilo
    na terceira; Dinodontossauro, Herrerassauro, Pampafoneu e Prestossuco na quarta; Saltassauro e
    Escorpiovenator na quinta.
  - **Bacia Ribeirinha:** Tupandáctilo, Estupêndemis, Prionossuco e Purussauro.
  - **Terras Altas Ancestrais:** Braquitraquelopan, Amargassauro e Maip.
  - **Deserto de Areia, de Gelo e Terras Queimadas:** Gliptodonte e Doedicuro; o Urso-de-cara-curta;
    Notiomastodonte, Dentes-de-sabre e Giganotossauro.
  - Nove são passivas e fogem, seis reagem se forem atacadas e quinze são territoriais; cinco delas
    investem contra você (Escorpiovenator, Maip, Urso-de-cara-curta, Dentes-de-sabre e Giganotossauro).
  - O saque usa só recursos que já existem: couros, ossos, penas, osteodermas, cascos e dentes,
    com uma chance pequena de fóssil raro nas espécies grandes.
  - Os nomes estão em português e em inglês, e o Auto-Farm reconhece todos.
- **Login no Windows.** A mensagem "Não foi possível acessar o arquivo privado da sessão" cobria
  cinco falhas diferentes, inclusive o botão Jogar não conseguir abrir o jogo. Cada falha agora tem
  a sua mensagem, com o motivo dado pelo sistema (por exemplo, "acesso negado (código 5)"), e o
  `launcher.log` registra a causa. No Windows, um arquivo de sessão somente leitura deixa de impedir
  o login e a saída da conta.
- **Desempenho.** A diferença de +0,3 ms da capital medida na 0.9.5 era a diferença de clima entre
  os dois mundos de teste, não uma regressão; com o clima igualado a diferença é de +0,02 ms.

Thirty Creature Lab species enter the world (ADR-0071):

- **Species:** thirty authoritative forms with public ordinals `53..=82`, one habitat each in ten
  existing regions. Placement keeps herds 18 m and predators 35 m from worn trails and keeps every
  habitat clear of the others, checked by the generator and by
  `adr0071_creature_expansion_contract.rs` with the real navigation grid.
- **Models:** each species publishes through the Asset Factory with three LODs (about 7000, 3000
  and 1100 triangles), a rig and 30 Hz clips, all with `visual_review: pending`. Known
  approximations are listed in [the species notes](../creature_lab/SPECIES.md) and
  [the lab status](../creature_lab/STATUS.md); *Tupandactylus* keeps one short dark crease on its
  sail.
- **Combat:** nine passive, six defensive and fifteen territorial species; every strike is a
  plain reach attack. All stats, levels, loot chances and spawn cadence are proposed until a
  playtest reviews them.
- **Launcher:** `Problem::Launch` and `Notice::System` name the failed step and carry only the
  `io::ErrorKind` and the raw code (C010-I03); `account::make_writable` clears a read-only
  `credential.token` on Windows before it is replaced or removed.
- **Catalog capacity:** `MAX_BODIES` 64 to 128 and `MAX_WILDLIFE` 48 to 96, both load-time bounds
  only.

The world protocol stays at **1.34** and the database migrations at **1022**; the catalog moves to
revision **32** and the backend manifest to **18**. A client older than catalog revision 32 does
not know the new ordinals, so server and client must be updated together; the release installer
rebinds the catalog with the new content first.

Owner report: [Creature Lab Expansion 01](../phases/CREATURE-EXPANSION-REPORT.md).
