# Manifestos portáteis de Events

O manifesto é a definição portátil de um Event customizado. Ele não é um
template separado e não contém estado operacional de Pools, usuários ou
predictions.

## Formato

O formato exportado é `schemaVersion: 4` quando há papéis atribuídos,
`schemaVersion: 3` quando há artistas sem papéis e `schemaVersion: 2` para
eventos sem vínculos; a importação também aceita `schemaVersion: 1`.
A ordem dos arrays `items`, `options` e
`links` é a ordem canônica do evento. O export é JSON UTF-8 indentado, estável,
com newline final, e usa o nome de arquivo `{slug}.json`.

O conteúdo inclui metadata do evento, itens `single_choice`, `multiple_choice`
ou `numeric`, opções, regras numeric/multiple-choice, `lockAt`, `revealAt`,
`imageUrl`, links editoriais e, quando houver upload interno, referências
portáteis `coverAsset`/`imageAsset` no formato:

```json
{"kind":"asset","sha256":"<64 hex>","mediaType":"image/webp"}
```

As referências são hashes do master WebP, nunca IDs internos, caminhos locais ou
base64. O JSON externo continua sendo preservado como fallback quando não há
asset interno.

## Artistas compartilhados

Administradores podem cadastrar artistas no catálogo em Admin → Edições e
vinculá-los a uma opção no Builder. Cada artista recebe um UUID global gerado
pelo sistema, que não muda quando seu nome ou imagem muda; a referência externa
é opcional e não identifica automaticamente cadastros iguais. A opção continua
tendo seu próprio ID e texto, independentemente do catálogo. Vários artistas
podem ser vinculados em ordem e o mesmo artista pode participar de vários eventos.
Não é possível excluir um artista enquanto houver vínculos em qualquer revisão.

Uma opção usa sua própria imagem, se houver; caso contrário, usa dinamicamente
a primeira imagem disponível dos artistas vinculados em ordem. Sem imagem, a
interface exibe um placeholder. A imagem global não é copiada para a opção.
Alterá-la pode modificar a apresentação de eventos publicados ou históricos,
sem modificar o texto da indicação, os palpites ou os resultados. Cada revisão
preserva a lista e a ordem dos vínculos; restaurá-la não reverte os dados globais.

O manifesto v3 inclui `artists` com os dados dos artistas efetivamente vinculados
e `artistIds` ordenados em cada opção. IDs globais são mantidos no destino. O
preview informa novos artistas e bloqueia a aplicação quando um ID existente tem
dados divergentes. Imagens internas são identificadas pelo SHA-256 do master,
não por IDs ou URLs locais; URLs externas são comparadas após remover espaços.
Pacotes incluem os masters internos dos artistas junto aos demais assets. Como
um artista é compartilhado, a importação não sobrescreve automaticamente seu
cadastro. Resolva divergências no catálogo ou na origem antes de validar de novo.

Cada vínculo pode ter zero ou mais papéis: `primary` (Principal), `featured`
(Participação especial), `collaborator` (Colaborador), `composer` (Compositor),
`lyricist` (Letrista), `producer` (Produtor), `performer` (Intérprete), `director`
(Diretor), `creator` (Criador) e `other` (Outro). Papéis pertencem às opções
das versões, não ao catálogo. A ordem dos artistas é definida pelo array; a
ordem dos papéis é canonicalizada e não afeta o fingerprint.

No v4, uma opção representa vínculos como `"artists": [{"artistId":"<uuid>",
"roles":["primary","composer"]}]`. Uma lista vazia de papéis não remove o
vínculo; `artistIds` em v3 também representa vínculos sem papéis. O fingerprint
de um v4 sem papéis corresponde ao v3 de mesma estrutura. Se uma importação de
um manifesto antigo remover papéis, o preview apresenta essa mudança para a
próxima revisão. Clientes da API antiga que enviam `artistIds` preservam os
papéis dos artistas mantidos e podem reordená-los.

Exemplo reduzido (UUID e data ilustrativos):

```json
{
  "schemaVersion": 3,
  "name": "Grammy Awards 2027",
  "slug": "grammy-awards-2027",
  "kind": "custom",
  "artists": [{
    "id": "11111111-1111-4111-8111-111111111111",
    "name": "Artista Exemplo",
    "externalReference": null,
    "imageUrl": "https://example.com/artista.webp"
  }],
  "items": [{
    "externalKey": "album-of-the-year",
    "kind": "single_choice",
    "title": "Album of the Year",
    "lockAt": "2027-02-01T20:00:00-03:00",
    "revealAt": "2027-02-01T20:00:00-03:00",
    "options": [
      {"externalKey": "album-a", "label": "Álbum A — Artista Exemplo", "artistIds": ["11111111-1111-4111-8111-111111111111"]},
      {"externalKey": "album-b", "label": "Álbum B"}
    ]
  }]
}
```

Na exportação real, os IDs são os gerados no cadastro. Um catálogo com imagem
interna usa `imageAsset` com `kind`, `sha256` e `mediaType`, em vez de `imageUrl`.

O conteúdo não inclui IDs internos, usuários, Pools, scoring, predictions,
leaderboard, reações, sessões, resultados oficiais, timestamps internos ou
secrets.

## Promotion DEV → PROD

1. No DEV, crie ou edite o Event no Builder.
2. Na aba Admin → Events, escolha `Exportar JSON`.
3. Leve o arquivo para o ambiente PROD-like.
4. Escolha `Importar JSON` e execute `Validar e visualizar`.
5. Revise o resumo e o diff.
6. Confirme `Aplicar manifesto`.
7. O Event novo nasce como `draft`; revise-o no Builder e publique-o
   explicitamente.

O preview não altera o banco. O apply repete a validação, verifica o fingerprint
da base e executa todas as alterações em uma transação.

## Fingerprints e diff

O pipeline é:

```text
parse → normalize/canonicalize → validate → fingerprint → compare/plan → apply
```

Whitespace, pretty-print e ordem das propriedades JSON não mudam o resultado.
O `baseFingerprint` cobre os campos do Event, os IDs e a ordem dos vínculos de
artistas e os papéis atribuídos. Dados globais dos artistas são conferidos separadamente no preview e
novamente na transação de aplicação; alterações nesses dados não modificam o
fingerprint da revisão. Pools, predictions e audit logs também não o invalidam.

Alterações de nome, descrição, imagens e links são editoriais. Alterações de
perguntas, opções, ordem, vínculos ou regras são estruturais e ficam em uma
revisão de trabalho, que precisa ser publicada explicitamente. Divergências no
catálogo global de artistas são conflitos e impedem a importação.

## CLI

O comando legado continua disponível:

```text
import-custom-event --file evento.json --dry-run
import-custom-event --file evento.json --apply
```

O CLI e a UI criam ou atualizam uma revisão de trabalho; a publicação é uma
operação separada.

A aba Admin de Events exibe status, autoria, contagens de perguntas/opções/pools
e `updatedAt`; esses contadores são apenas uma projeção operacional e não entram
no manifesto nem no fingerprint.

## Smoke recomendado

Use dois bancos descartáveis:

```text
DEV export A
PROD import A → Create → Apply
PROD import A novamente → NoChange

DEV altera somente metadata → export B
PROD preview B → SafeUpdate → Apply

DEV altera título/label/configuração estrutural → export C
PROD preview C → SafeUpdate → Apply em revisão → publicar explicitamente

DEV altera dados de artista que já divergem do catálogo PROD → export D
PROD preview D → Conflict → zero alterações
```

O VMA 2026 deve preservar 19 itens, 121 opções, metadata e links no round-trip.

Para repetir o smoke de serviço sem depender de bind TCP local, rode:

```text
cargo test --workspace http_tests::case_40::contextual_asset_upload_http_smoke_without_tcp -- --exact --test-threads=1
cargo test --workspace http_tests::packages::builder_http::user_event_builder_asset_pool_flow_works_without_tcp -- --exact --test-threads=1
cargo test --workspace http_tests::packages::admin_http::admin_package_http_flow_works_without_tcp -- --exact --test-threads=1
cargo test --workspace http_tests::packages::shared_artists::package::shared_artist_package_across_databases -- --ignored --exact --nocapture
```

O último teste usa bancos e diretórios de assets independentes para verificar
transferência de artistas, imagem por hash, reimportação e conflito de cadastro.

Esses comandos exercitam o serviço e o Router em memória. O smoke visual pela
UI ainda deve ser executado em um host onde o navegador consiga acessar o
servidor local.

## Upload e storage de assets

O Builder oferece upload de capa e de imagem de opção; URL externa fica como
opção avançada. O servidor aceita somente JPEG, PNG e WebP reais, limita o upload
a 10 MB e a imagem a 25 MP, aplica orientação EXIF, remove metadata ao reencodar
para WebP e gera `thumb` (até 320 px), `card` (até 640 px), `cover` (até 1280
px) e `master`, sempre preservando proporção e sem upscale/crop.

Os arquivos ficam no `AssetStore` de filesystem, configurável por
`PRESUMIDOS_ASSET_DIR`. Em Docker, o compose usa `/data/assets`, no mesmo volume
persistent de `/data/bolao.db`. Não existe biblioteca de assets nem S3/MinIO
nesta fase. Assets órfãos podem permanecer no storage; não há garbage collector.
Em produção a configuração exige um caminho absoluto; não use o filesystem
efêmero da camada da imagem do container.

`GET /media/assets/{assetId}/{variant}` serve WebP com cache immutable e ETag
baseado em hash. Assets ligados a Events publicados/finalizados são públicos;
assets de draft exigem a sessão do dono ou de admin. O upload/remove exige sessão,
CSRF e a mesma política editorial do manifesto. O dono ou um administrador pode
trocar/remover a mídia do próprio Event publicado; isso não libera edição de
perguntas, opções, datas ou regras.

Na troca de imagem, os novos bytes são decodificados e gravados em staging antes
de alterar a referência do Event. O promote usa um diretório endereçado pelo
hash; somente depois da validação do arquivo a transação SQLite grava `assets`,
variants e a FK contextual. Se a validação ou o promote falhar, a referência
anterior permanece. Como filesystem e SQLite não compartilham transação, uma
falha posterior aciona compensação sob `BEGIN IMMEDIATE`: hash sem referência,
suas rows e seu diretório são removidos de forma serializada. A limpeza geral de
órfãos não é automática e fica fora desta fase.

Para backup, preserve o banco SQLite e o diretório de assets como um par. O
backup operacional gera `ferrugem-*.db` e `ferrugem-assets-*.tar.gz`; restaurar
somente um deles pode deixar referências sem arquivo ou arquivos sem referência.
Após restore, execute `PRAGMA integrity_check`, confira a presença do volume de
assets e faça um export/import de verificação. O storage deve estar em volume
persistent e incluído no snapshot do host.

## Event Package

`Exportar pacote` gera `{slug}.zip` com `manifest.json`, `import-mappings.json`
e, para cada asset interno referenciado, um master `assets/<sha256>.webp`. Variants nunca são
transportadas: são reconstruídas no ambiente destino. O pacote é UTF-8,
deduplicado por SHA-256 e não contém IDs de opções ou revisões, usuários, pools,
scoring, predictions, resultados ou secrets. Os UUIDs globais dos artistas são
transportados como identidades compartilhadas.

O arquivo `import-mappings.json` tem `format: "presumidos.import-mappings"` e
`schemaVersion: 1`. Ele associa chaves externas do evento e de seus artistas às
identidades correspondentes e associa chaves externas de categorias e opções às
suas chaves lógicas no manifesto. Somente mapeamentos presentes na versão
exportada são incluídos. IDs de linhas de categorias e opções são criados no
destino. Pacotes antigos sem esse arquivo continuam aceitos.

O preview bloqueia chaves associadas a identidades diferentes. A aplicação
confere novamente os conflitos e grava os mapeamentos na mesma transação da
revisão e da auditoria. Uma chave lógica movida para outra categoria continua
sendo uma nova opção; não são reassociados palpites de outras versões.

O import valida zip slip, caminhos absolutos, diretórios, symlinks, entradas
extras/duplicadas, quantidade/tamanho descompactado, UTF-8, WebP real, pixels e
hash do conteúdo. Preview mostra o plano do manifesto e assets existentes/novos;
apply ingere apenas masters ausentes e aplica o mesmo Manifest Service do JSON.
Fingerprint obsoleto é rejeitado antes de ingerir assets; se uma aplicação falhar
depois da ingestão, a compensação remove os assets novos que não ficaram
referenciados. O Event criado pela UI nasce `draft`; uma segunda importação
idêntica é `NoChange` e não duplica Event, items, opções ou links.

## Compatibilidade e operação

JSON v1–v3 continuam aceitos; eventos sem artistas são exportados no formato
canônico v2, com artistas sem papéis no v3 e com papéis no v4. A importação cria uma revisão de
trabalho e não publica automaticamente. Não há botão force para conflitos do
catálogo global.

Eventos administrativos e comunitários continuam sendo a mesma entidade
`Event`; autoria, autorização e riqueza editorial são políticas, não tabelas
paralelas. Pools, Predictions, scoring e resultados não são alterados pelo
gerenciamento de apresentação.
