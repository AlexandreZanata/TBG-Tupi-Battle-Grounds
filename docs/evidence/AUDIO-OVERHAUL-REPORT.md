# TBG Origins — relatório da reformulação de áudio (AUDIO00–AUDIO10)

Relatório para o proprietário. Branch `phase/origins-audio-factory`, a partir de
`origin/main` `601180c3`, com a `main` em `280da38c` integrada por merge em
2026-12-03. Decisão registrada no
[ADR-0032](../decisions/ADR-0032-audio-factory-and-presentation-cues.md);
instruções de reprodução em [tools/audio/README.md](../../tools/audio/README.md).

**Limite principal:** o agente não ouve áudio. Níveis, durações, hashes, licenças,
tom de voz e texto falado foram medidos; a qualidade sonora em si depende da sua
audição na página gerada por `python tools/audio/cli.py preview`.

## 1. Antes (AUDIO00)

117 arquivos OGG, 2,8 MB: 59 efeitos, 54 vozes, 4 ambientes.

| Origem | Arquivos |
| --- | ---: |
| Fatias de música gerada (`gemini:music_gen` e derivados) | 33 |
| Senoide + ruído procedural | 30 |
| Voz TTS do explorador (`gemini:read_aloud`) | 30 |
| Guarda e batedora derivados do explorador por mudança de pitch | 24 |

Falhas confirmadas no motor:

- o disparo soava na borda da ação replicada, até 0,48 s antes do clarão e do projétil;
- vida e morte vinham do snapshot mais novo, então a morte podia soar antes do impacto;
- o backend de navegador descartava o pan estéreo (`let _ = pan;`);
- o pan seguia a direção do personagem, espelhado em relação à tela em terceira pessoa;
- cada evento tinha um único arquivo, sem variação.

## 2. Ferramentas e modelos (AUDIO01)

| Recurso | Situação |
| --- | --- |
| Stable Audio 3 Small SFX | **Não usado.** Modelo restrito no Hugging Face e a máquina não está autenticada. Aceitar os termos é decisão sua. |
| Qwen3-TTS 1.7B VoiceDesign + Base (Apache-2.0) | Usados para as vozes, localmente, 4,2 GB de VRAM. |
| Chatterbox | Não instalado. Fica como alternativa se a interpretação das falas parecer contida. |
| Freesound | 74 gravações CC0 fixadas com autor, licença e SHA-256. |
| Sonniss, bibliotecas pagas, APIs externas | Não usados. |

A Audio Factory (`tools/audio/cli.py`) tem `doctor`, `survey`, `pin`, `generate`,
`build --changed`, `preview`, `registry` e `session`. Uma receita JSON descreve
camadas de gravações reais e de síntese de apoio, a cadeia de processamento e o
alvo de loudness de cada evento.

## 3. Depois

| Grupo | Arquivos | Tamanho |
| --- | ---: | ---: |
| Armas: disparo, recarga, trava, equipar | 60 | 0,46 MB |
| Impactos de projétil | 18 | 0,12 MB |
| Criaturas: vocais, ataques, mortes, quedas | 185 | 1,90 MB |
| Passos (criaturas e humanos) | 120 | 0,74 MB |
| Foley de sela e tecido | 11 | 0,10 MB |
| Interface | 14 | 0,11 MB |
| Ambientes (estéreo, 30 s) | 4 | 1,50 MB |
| Vozes (3 personagens, pt-BR e en-US) | 118 | 1,74 MB |
| **Total** | **530** | **6,66 MB** |

Todos os arquivos saem da Audio Factory; os efeitos e vozes são mono 48 kHz.

Nenhum arquivo de música gerada ou senoidal permanece.

- **Armas (AUDIO02):** as seis têm disparo (4 variações), recarga, trava, equipar
  e impacto (2–3 variações cada), a partir de gravações reais de pederneira,
  revólver de pólvora negra, espingarda, arco longo e besta. A pistola dupla tem
  um estampido por cano; o jogo toca dois, a 48 ms, junto dos dois clarões.
- **Animais (AUDIO04–05):** quinze espécies em nove famílias, com chamado,
  preparo, ataque, dano, morte, queda do corpo e passos. A capivara usa a única
  gravação real de capivara CC0 encontrada, mais porquinho-da-índia (mesma
  família, Caviidae). Animais extintos são reconstruções a partir de parentes e
  análogos vivos, declaradas como ficção em cada receita. A capivara é passiva
  e não tem mais som de ataque.
- **Passos e foley (AUDIO06):** passos humanos em grama, terra, lama e água;
  passos por espécie conforme o peso; sela, tecido, montar e desmontar.
- **Vozes (AUDIO07):** 118 falas em 12 grupos para Explorador, Guarda e Aventureira, nos dois idiomas. Cada personagem tem uma voz sintética original: uma referência desenhada por descrição e escolhida pelo tom (Explorador 118 Hz, Guarda 103 Hz, Aventureira 213 Hz), e todas as falas clonadas dela. A primeira tentativa, com uma descrição por fala, foi descartada: o Explorador em português variava de 109 a 279 Hz. Com a referência, o desvio mediano de tom por fala ficou entre 0,3 e 1,6 semitom (máximo 4,1). O reconhecimento de fala confirmou o texto de todas as falas (pior caso 0,84, na interjeição "Ugh... tô bem."). Novos gatilhos no jogo: desmontar, vida baixa, mini-boss próximo, coleta, entrada em região e derrota.
- **Ambiente e interface (AUDIO08):** quatro camas naturais em estéreo, de 30 s,
  sem música (vento, aves, insetos, água, fogueira); sons de bolsa, coleta,
  moeda, experiência, portal e Evolução em couro, madeira, osso e metal.

## 4. Motor (AUDIO03 e AUDIO09)

| Som | Dispara quando |
| --- | --- |
| Disparo | o projétil sai do cano na tela; um por cano |
| Impacto | o primeiro projétil chega ao ponto de contato |
| Trava da recarga | o gesto de recarga cruza 72 % |
| Passo | o pé toca o chão na animação; corrida usa `run_step` |
| Dano e morte | a reação fica visível, depois do impacto apresentado |
| Queda do corpo | a animação de morte chega a 55 % (constante provisória) |
| Ataque de criatura | a pose de golpe começa |

- Um evento com mais de 0,4 s não toca: entrar no AOI, reconectar ou reutilizar
  um modelo não repete sons antigos. Nenhum campo novo foi replicado.
- Cada som tem um papel com alcance, prioridade e variação próprios: passo
  humano 8 m, passo de criatura 15 m, vocal 22 m, ataque 26 m, disparos e
  mini-bosses até os 48 m do AOI. Filtro passa-baixa por distância.
- 24 vozes simultâneas; quando lotado, sai o som menos importante.
- Ouvinte na posição do personagem, orientado pela câmera.
- O navegador usa as mesmas regras, com `StereoPannerNode`, `playbackRate` e
  `BiquadFilterNode`.

Não ligados, por falta de dado observável no cliente: alerta, agressão e fuga
das criaturas; passagem do projétil; passos em pedra e madeira; esforço do
cavaleiro; seleção, confirmação e erro de interface.

## 5. Validação

Nível de validação: frente de trabalho, com as checagens direcionadas pedidas
no roteiro. Nenhuma suíte completa foi executada.

| Checagem | Resultado |
| --- | --- |
| `cargo fmt --all -- --check` | Passou. |
| `cargo check -p tbg-world-client --lib` (lock compartilhado, 2 jobs) | Passou. |
| `cargo test -p tbg-world-client --lib -- game::audio game::cues game::locomotion::cues` | 22 passaram, 0 falharam. Inclui disparo no cano e nunca na borda do snapshot, um som por cano, silêncio no primeiro avistamento e na troca de cena, dano/morte no momento apresentado, falas novas. |
| `cargo check -p tbg-world-client --lib --target wasm32-unknown-unknown` | Passou: o backend Web Audio compila. Não foi executado em navegador. |
| `python tools/audio/cli.py registry` | Consistente: todo arquivo existe, confere com o hash e tem origem registrada. |
| Sessão local com dois clientes (`scripts/origins-audio-session.sh` e `cli.py session`; servidor e PostgreSQL descartáveis, build debug, Xvfb, RTX 4060) | Dois percursos completos. **Caça** (carabina, besta, bacamarte; 9 disparos): todos com ataque sonoro junto ao lançamento, desvio mediano 11,5 ms e máximo 40,5 ms, com quadros de ~80 ms. **Arsenal** (pistola dupla, arco, mosquete; 6 disparos, catálogo final de 530 sons): desvio mediano 7,5 ms e máximo 28,5 ms, com quadros de ~55 ms; dois impactos ouvidos um tempo de voo depois, em média 21 ms. O segundo jogador, parado no Posto, ouviu os mesmos tiros 17–19 dB mais baixos. Na primeira captura os passos da montaria tinham pico igual ao dos tiros; o ganho dos passos foi reduzido nas receitas. |
| Depois do merge da `main` (`280da38c`) | `cargo fmt --all -- --check`, `cargo metadata --locked`, catálogo de jogo, registro de assets, cadeias de mip e `cli.py registry` passaram; os mesmos 22 testes de áudio passaram de novo. A checagem wasm e as sessões gravadas não foram repetidas nessa árvore. |
| Build Windows | Não executado. |

Medições pedidas:

| Medida | Valor |
| --- | --- |
| Tamanho do pacote de áudio | 6,66 MB em 530 arquivos (antes: 2,8 MB em 117). O limite de 5,0 MB citado no ADR-0030 foi ultrapassado; o ADR-0032 propõe 8 MB. |
| Sons simultâneos | Limite de 24 efeitos + 1 voz + ambiente, igual ao anterior; substituição por prioridade. Pico real em jogo não foi instrumentado. |
| Memória de áudio | Não medida. Os clipes continuam decodificados sob demanda e em cache; os da arma equipada são pré-decodificados. |
| Clipping | Nenhuma amostra em fundo de escala nas quatro capturas (pico máximo −2,7 dBFS). O limitador suave do mixer foi mantido. |
| Disparo visual × som | Dentro do mesmo quadro nas duas sessões (desvios acima). O deslocamento fixo entre o relógio do log e a captura (0,13–0,18 s) inclui a latência da própria gravação e não é atribuível ao jogo. O duplo estampido da pistola é coberto por teste; na captura os dois estampidos se sobrepõem e não são separáveis com segurança. |
| FPS antes × depois | Não comparável. As sessões rodaram em build debug sob Xvfb, com dois clientes e a máquina ocupada por outras frentes (carga 15–17): 12,5 FPS médios na caça e 18,3 no arsenal. Não houve build de referência do `main` na mesma condição. |

## 6. Pendências e limites

- **Audição humana.** É o critério que falta para tudo: armas, animais, vozes e
  ambientes. Espere ajustes de receita depois de ouvir.
- **Interpretação das vozes.** A clonagem a partir da referência garante a mesma
  voz em todas as falas, mas não recebe direção de cena; a entonação vem da
  referência e da pontuação. Se soar contida, o próximo passo é um passe
  expressivo (por exemplo Chatterbox) mantendo a mesma referência.
- **Similaridade de locutor.** O índice do modelo dá 0,93–0,98 até entre
  personagens diferentes, então não prova consistência. A seleção usa o tom
  fundamental medido; o registro guarda os dois valores.
- **Stable Audio 3.** Depende de você aceitar os termos e autenticar a máquina.
- **Windows e navegador.** Sem evidência de execução. O contrato de desktop
  marca os dois como pendentes.
- **Queda do corpo.** Usa uma fração fixa da animação; os clipes não trazem
  marcador de contato com o chão.
- **Latência absoluta.** A captura mede o alinhamento relativo entre som e
  lançamento, não a latência do dispositivo de saída.
- **Gravações.** São as prévias com perdas do Freesound (mesma licença CC0 dos
  originais). Os originais exigem conta.
- **Nada foi instalado nem publicado em produção.** A branch foi enviada ao
  GitHub para revisão em pull request, a pedido do proprietário; o merge é dele.
