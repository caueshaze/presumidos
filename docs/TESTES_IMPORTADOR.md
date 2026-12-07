# Testes de concorrência, portabilidade e escala

A suíte normal do servidor é executada em série para evitar interferência entre
fixtures HTTP que compartilham o servidor de testes:

```bash
cargo test --locked -p ferrugem-web -- --test-threads=1
```

Quatro testes aparecem como `ignored` nessa suíte porque iniciam **outros
processos**, cada um com banco SQLite e diretório de assets próprios. O processo
principal usa configurações e pool globais inicializados uma única vez; misturar
os ambientes no mesmo processo poderia reutilizar o banco incorreto. Os testes
são obrigatórios no CI e devem ser executados explicitamente:

```bash
scripts/test-importer-isolated.sh
```

O script verifica se cada teste existe antes de executá-lo, para que um nome
alterado não resulte em uma execução vazia. O workflow
[importer.yml](../.github/workflows/importer.yml) executa a suíte normal e esse
script em pushes e pull requests. Não é necessário apontar `DATABASE_PATH` para
`bolao.db`; os processos criam os próprios bancos sob o diretório temporário.

Os quatro testes isolados são:

- `package_promotion_two_sqlite_smoke`: promoção de pacotes entre bancos,
  revisões, assets e preservação de palpites.
- `shared_artist_package_across_databases`: artistas e imagens internas em
  ambientes com e sem o asset previamente armazenado.
- `mapped_package_survives_transfer_and_bulk_reimport`: mapeamentos entre A e B,
  reimportação, IDs preservados e conflitos inseridos após a prévia.
- `bulk_import_concurrency_scale_and_history`: dois planos simultâneos para a
  mesma revisão, criação concorrente de chave externa, invalidação por mudança
  no catálogo, falha injetada com rollback, escala e publicação com histórico.

Os testes de escala geram 100 categorias, 1.000 opções e dois papéis por opção.
Um perfil reutiliza 1.000 participantes do catálogo; o outro cria 1.000. Cada
perfil reimporta o JSON e compara os IDs das categorias e opções. A saída
`BULK_SCALE` registra tempos em milissegundos das chamadas diretas ao serviço,
sem transporte HTTP, e picos de RSS em KiB, coletados
em `/proc/self/status` (`VmHWM`). Os picos são **cumulativos do processo** até o
fim de cada fase, incluem runtime e banco e não representam memória alocada
exclusivamente pelo importador. Em sistemas sem `/proc`, a medição aparece como
`None`; o CI usa Linux. Os resultados variam com máquina e carga; o teste exige
que a chamada ao serviço de prévia termine em menos de 10 segundos, o mesmo
valor do limite HTTP padrão. Isso não mede serialização ou transporte HTTP e não
estabelece um limite de memória ou de aplicação.

Exemplo observado em 16/11/2026, Linux x86_64, Rust 1.96.0, execução local:

| Participantes | Prévia | Aplicação | Reimportação completa | Pico inicial | Pico após prévia | Pico após aplicação |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1.000 reutilizados | 125 ms | 359 ms | 710 ms | 46.524 KiB | 53.704 KiB | 57.844 KiB |
| 1.000 novos | 104 ms | 371 ms | 688 ms | 46.568 KiB | 53.012 KiB | 57.208 KiB |

A reimportação medida inclui geração e aplicação de um novo plano. Os números
são uma observação local, não uma garantia de desempenho em produção.
