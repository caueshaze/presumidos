# API administrativa do importador universal

As rotas usam a sessão administrativa normal. Os POSTs exigem o cabeçalho `X-CSRF-Token`; a aplicação exige também confirmação administrativa recente, obtida pelo fluxo existente de reautenticação. Os erros HTTP usam o formato `{"error":"mensagem"}`; erros internos também podem incluir `errorId`.

## Prévia

`POST /api/admin/events/bulk-import/preview`

```json
{
  "content": "{...JSON do formato presumidos.bulk-import...}",
  "mode": "merge",
  "decisions": { "eventId": null, "artists": {} }
}
```

`content` contém o documento JSON como string. Os modos são `merge`, `create_only` e `sync`. `decisions` é opcional. Para resolver um conflito, informe `eventId` ou uma entrada em `artists` indexada pela chave externa do participante: por exemplo, `{"action":"link","artistId":"UUID","onConflict":"keep"}`. As ações de identidade incluem `link` e `create`; a divergência de dados pode ser resolvida com `keep` ou `accept`. Solicite outra prévia após alterar decisões.

A resposta contém contagens, `changes`, `warnings` e `conflicts`. Apenas uma prévia sem conflitos retorna `planId` e `stateToken`. O plano pertence ao administrador que o criou e expira após 30 minutos. A validação limita tamanho, profundidade e conteúdo do documento; há no máximo duas prévias simultâneas e um prazo de validação.

## Aplicação

`POST /api/admin/events/bulk-import/apply`

```json
{ "planId": "UUID-do-plano", "stateToken": "token-da-previa", "confirmSync": false }
```

Para `sync`, `confirmSync` deve ser `true`. O estado é conferido novamente dentro da transação. Se o destino mudou, o plano expirou, já foi consumido ou pertence a outro administrador, a aplicação falha; faça uma nova prévia quando necessário. A resposta é o relatório da aplicação.

## Relatório

`GET /api/admin/events/bulk-import/{planId}/report`

Retorna o mesmo relatório ao administrador que criou e aplicou o plano. Uma consulta a plano não aplicado, inexistente ou pertencente a outra conta retorna 404.
