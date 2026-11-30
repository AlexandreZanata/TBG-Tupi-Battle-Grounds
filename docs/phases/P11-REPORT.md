# P11 — Cliente 3D em desktop e navegador

**Branch** — `phase/origins-game-base`. A fase partiu da base P10
verificada em `e3a809d6`.

## Entrega

A Capital e a Floresta Exterior têm materiais de terreno distintos,
uma marca no chão para cada passagem do catálogo e uma indicação de
rumo e distância no HUD. Clique e Tab selecionam a criatura visível.
Space envia o golpe ao servidor e R reconecta o cliente quando a sessão
fecha. O HUD exibe a confirmação e restaura o saldo ao reconectar. O servidor decide o efeito.

O caminho web usa Trunk 0.22.1, wasm-bindgen 0.2.130 e WebGL2.
O cliente carrega o mesmo registro e os mesmos GLBs da janela nativa.
A página aceita o arquivo de credencial de desenvolvimento e entrega
seu valor ao cliente em memória. O endereço do servidor e a origem da
página usam loopback. [Instruções](../DEVELOPMENT.md#desktop-browser-preview)

## Verificação por alvo

- **Linux** — A rota gráfica passou com duas sessões em Xvfb e PostgreSQL
  19. O segundo jogador saiu da área de interesse. A primeira janela
  atravessou para a floresta, selecionou a criatura, recebeu um crédito
  confirmado e recuperou o saldo depois de R no mesmo cliente. A versão
  final também mostrou os dois atores com a representação de contingência
  quando o registro visual da fixture foi rejeitado.
- **Web desktop** — O Chrome admitiu o cliente na primeira tentativa
  após a correção da abertura da sessão. A rota verificou movimento,
  saída de AOI, travessia, seleção por clique, golpe, crédito e
  reconexão com o saldo preservado. Trunk gerou o pacote WebGL2 local.
- **Windows** — Caminho nativo compartilhado preparado. Este host Linux
  não tem runner nem alvo Windows instalado.

[Comandos, capturas e medições](../evidence/P11-DESKTOP-PRESENTATION.md)

## Pendências

A comparação visual exata, a paridade de movimento e a janela
redimensionada seguem pendentes. No Chrome, a amostra debug registrou
p95 de 97 ms entre callbacks de quadro, acima da meta de 16,7 ms.
A captura Linux final conferiu também a correção do glifo no HUD.
