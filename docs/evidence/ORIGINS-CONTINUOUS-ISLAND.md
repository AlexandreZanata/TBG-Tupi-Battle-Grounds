# TBG Origins · Ilha e atlas contínuo

O candidato foi implementado na branch local `codex/origins-continuous-island`, derivada de
`d9be916e`. As decisões de topologia estão no [ADR-0076](../decisions/ADR-0076-continuous-island.md).

- Os terminais da cidade ficam a oeste para o Coliseu de Duelos e a leste para o Deserto Congelado.
  A rede terrestre chega aos dois desertos. Roteamento comum no atlas usa as trilhas.
- As travessias a pé preservam o modo de locomoção e a orientação. A autoridade continua transferindo
  a posse da sessão entre setores nos portões.
- A Serraria, a Pedreira do Basalto, a Mina das Terras Altas e o Posto dos Cipós usam estoques locais
  e o mesmo cofre pessoal. O teste descartável confirmou compra idempotente, depósito de item e
  moedas e leitura do mesmo cofre na cidade após reiniciar o servidor.
- Os portões físicos usam modelos da Asset Factory. Cinco composições renderizadas no Blender
  foram inspecionadas antes da integração do candidato.

## Verificação

Os comandos Cargo usaram o lock não bloqueante `/tmp/tbg-validation-$(id -u).lock`,
`CARGO_BUILD_JOBS=2`, `CARGO_PROFILE_DEV_DEBUG=0` e `CARGO_INCREMENTAL=0`.

```sh
cargo test --offline -p tbg-world-core --test adr0027_riding_contract --test adr0057_lawless_zones_contract --test p06_content_contract --test adr0065_world_expansion_contract --test adr0061_gateway_clearance --test adr0030_motion_loadout_contract
cargo test --offline -p tbg-world-backend --test chronicles_world
scripts/origins-db-fixture.sh cargo test --offline -p tbg-world-server --test regional_production_pg c016_field_post -- --ignored --test-threads=1
cargo check --offline -p tbg-world-client --tests
cargo build --offline -p tbg-world-client -p tbg-world-server --bins
cargo test --offline -p tbg-world-client --lib game::map::
cargo test --offline -p tbg-world-client --lib game::orders::tests::
cargo test --offline -p tbg-world-client --lib game::world_layout::
cargo test --offline -p tbg-world-client --lib game::gateway::
python3 scripts/check-frame-rules.py
python3 scripts/refresh-content-catalog.py --check
python3 scripts/refresh-backend-manifest.py --check
git diff --check
```

Passaram 33 testes do núcleo, 16 de Chronicles, 29 do cliente Linux e o teste de compra e cofre
no PostgreSQL descartável. A compilação do cliente e do servidor para Linux e a checagem das regras de quadro passaram.
Houve um aviso preexistente no módulo de terceiros `wgpu-core`. Os dois manifestos foram verificados.

A sessão gráfica Linux abriu o atlas com `M` e deslocou a carta arrastando com o mouse.
Em uma segunda execução, o clique no Portão da Floresta gerou uma ordem de deslocamento.
O cliente mostrou a chegada montada à Floresta Exterior e o PostgreSQL descartável
confirmou a região `outer-forest`. A travessia desmontada foi exercitada no teste do núcleo.
A validação no Windows e a comparação de tempo de quadro permanecem pendentes.

```sh
scripts/origins-db-fixture.sh xvfb-run -a -s '-screen 0 1600x900x24 -nolisten tcp' /tmp/tbg-island-native-smoke.sh
```
