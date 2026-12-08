# Hotfix 0.9.4.2 — Relatório de entrega

**Branch** — `fix/origins-0.9.4.2-hotfix`, sobre `52291138` (`main` depois do PR #196). O envio, a
integração e a publicação seguem o pedido do dono de 2026-12-07 ("mande esse hotfix").

**Estado** — Seis pedidos do dono implementados e verificados no jogo real, menos duas lacunas
descritas em [O que ainda não foi verificado](#o-que-ainda-não-foi-verificado). Protocolo 1.33,
catálogo 30 e migrações até 1021, sem mudança. Uma regra do servidor mudou, então **cliente e
servidor precisam ser implantados juntos**.

Evidência, em inglês: [validação](../evidence/ORIGINS-0.9.4.2-HOTFIX-2026-12-07.md). Notas da
versão: [0.9.4.2](../releases/origins-v0.9.4.2.md). Contrato alterado:
[C012](../contracts/C012-combat-and-life-cycle.md), invariante `C012-I06`.

## O que o jogador vê

1. **Câmera atrás do explorador.** O padrão da terceira pessoa agora olha para a frente, como no
   Dino Storm. Ela acompanha a direção do corpo ao andar ou virar e fica parada quando o explorador
   para. Valores iniciais: inclinação de 27 graus, distância de 10,5 m.
2. **Câmera livre.** Botão direito e arrastar gira e inclina; roda aproxima e afasta; Home volta ao
   padrão; a vista fica salva. Clique curto com o botão direito continua dando a ordem de mover ou
   caçar, agora ao soltar.
3. **Montaria sem arma segura a sela.** Sem arma na mão, o explorador não faz a pose de atirar,
   nem durante o ataque do dino.
4. **A derrota sempre volta à Cidade dos Exploradores.** Contra criatura ou contra jogador. Só a
   derrota contra jogador mantém a proteção de chegada.
5. **Aviso de atualização** em tela cheia, no jogo e no lobby, com o fundo da fronteira em tons de
   entardecer no lugar do azul liso e um botão que baixa, mostra o progresso e reinicia.
6. **Mapa tático.** O texto do setor (nome e animais) quebra em linhas dentro do painel.

## Decisões do dono registradas

- **Retorno da derrota:** sempre a Cidade dos Exploradores. Antes, a derrota para criatura
  reaparecia na região onde aconteceu. A invariante `C012-I06` e a expectativa do seu teste foram
  atualizadas.
- **Padrões da câmera:** 27 graus, 10,5 m e olhar um pouco à frente do explorador. São valores
  propostos até o dono jogar e medir o conforto.
- **Andar de lado (A ou D)** não gira a câmera em círculos. Andar para a frente, ou na diagonal,
  traz a câmera para trás da nova direção.

## Verificação

Comandos e resultados completos estão na evidência. Em resumo:

| Verificação | Resultado |
| --- | --- |
| Formatação e regras de quadro | Limpas |
| Biblioteca do cliente | 430 aprovados, 0 falhas, 3 ignorados |
| Núcleo (`tbg-world-core`) | 194 aprovados, 0 falhas, em 39 binários de teste |
| Compilação dos testes do servidor | Compila sem erros (as suítes com PostgreSQL não foram executadas) |
| Capturas no jogo real | 10 imagens em `docs/media/hotfix-0.9.4.2/` (aviso em PT e EN, lobby, câmera antes e depois, giro, inclinação, afastamento, mapa, montaria sem arma) |

## O que ainda não foi verificado

1. **O ataque da montaria sem arma não foi gravado ao vivo.** O cenário de captura não tem criatura
   perto do ponto de entrada. A ausência de arma e de mira está coberta por testes de unidade e pela
   captura do cavaleiro parado com a garra; o golpe em si não foi filmado.
2. **O retorno da derrota contra criatura não rodou de ponta a ponta no servidor com PostgreSQL.**
   Está provado no núcleo e pelo caminho entre regiões que a derrota contra jogador já usa. O teste
   `p10_combat_reward_contract`, que segue uma derrota real, já falha na admissão
   (`ProtocolError(Unavailable)`) no commit-base, e a sua nova expectativa não chegou a executar.
3. **Cavaleiros de outros jogadores** não foram capturados. A porta de camada de arma trata o
   `weapon_id` 255 como desarmado, que é o que a rede envia para quem não tem arma, mas isso não foi
   gravado em jogo.
4. **O caminho de atualização pelo menu do lobby** e o progresso do download do aviso não foram
   exercitados em captura.
5. **Custo de quadro da câmera nova** não foi medido.
