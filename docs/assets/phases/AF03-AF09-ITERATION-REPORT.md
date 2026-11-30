# AF03 e AF09 — Primeiro terópode e consolidação do laboratório

O template `theropod_light_v1` gera três protótipos originais. A malha
usa uma construção contínua no Blender, com membros unidos ao tronco,
seções de articulação, garras e olhos rígidos e uma textura gerada de
512 × 512. Cada GLB tem 2.176 triângulos, um material e cerca de 195 KiB.
As variantes têm formato e alturas distintos e compartilham a mesma
assinatura de topologia e UVs.

O Blender 4.5.17 LTS gerou e renderizou as três variantes. O rebuild
forçado reproduziu os hashes dos GLBs. Os validadores aceitaram as
variações publicadas e duas exportações temporárias nos extremos de
0,8 m a 2,6 m. Passaram 27 testes focados do pipeline e 13 testes do
subconjunto após o ajuste para UVs inválidos.
[Catálogo](../ASSET-CATALOG.md) · [Evidências](../evidence/AF03-THEROPOD.md)

O Asset Lab lê o registro e abre os modelos pelo ID. O painel lateral
mostra o estado, as métricas da seleção e os controles. O atalho V
adiciona wireframe ao primeiro modelo estático. As capturas e relatórios
locais distinguem triângulos observados, estimativas do registro e tempo
até a seleção ficar pronta. No Linux com Vulkan, verifiquei os três
modelos renderizados e a sobreposição do raptor da floresta.
[Como gerar e inspecionar](../BLENDER-DEVELOPMENT.md)

Os modelos estão disponíveis para revisão de arte, sem vínculos de
gameplay. A próxima etapa da fábrica é AF04, dedicada a rig e pesos após
a revisão da forma. Captura de pose deformada, acessórios com cavaleiro,
LODs adicionais e métricas de draw calls e memória continuam nas fases
próprias.
