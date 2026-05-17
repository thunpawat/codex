# Task document management

Codex includes a lightweight `documents` CLI command for recording documents that belong to a task or event. Records are stored as JSON in `.codex/task-documents.json` by default, or in the path provided with `--store`.

## Document categories

The command supports these document types:

| CLI value | Category |
| --- | --- |
| `cash-bill` | บิลเงินสด |
| `co-registration` | เอกสารการร่วมลงทะเบียน |
| `event-required` | เอกสารที่ต้องใช้ระหว่างงาน |
| `meeting-minutes` | เอกสารบันทึกการประชุม |
| `report` | เอกสาร Report |

Run `codex documents types` to print the available values.

## Examples

Create a document for a task and attach a file path:

```shell
codex documents create \
  --task-id task-123 \
  --type cash-bill \
  --title "ค่าอาหารทีมงาน" \
  --file ./receipts/lunch.pdf
```

Create a document for an event and attach an existing attachment id:

```shell
codex documents create \
  --event-id event-456 \
  --type meeting-minutes \
  --title "บันทึกประชุมเตรียมงาน" \
  --attachment-id att_123
```

Filter documents by category:

```shell
codex documents list --type report
```

Update, show, and delete records by id:

```shell
codex documents update doc-123 --status archived
codex documents show doc-123
codex documents delete doc-123
```
