import { describe, expect, it, jest } from "@jest/globals";

import {
  createN8nDocumentEvent,
  DOCUMENT_CATEGORY_LABELS,
  N8nDocumentConnector,
  WorkDocumentRegistry,
} from "../src/documentManagement";

describe("WorkDocumentRegistry", () => {
  it("creates and summarizes the five work document categories", () => {
    const registry = new WorkDocumentRegistry();

    const documents = [
      registry.create({
        workId: "event-2026",
        category: "cash_receipt",
        title: "บิลเงินสดค่าอาหาร",
        status: "complete",
        attachments: [{ id: "file-1", name: "receipt.pdf", path: "./receipt.pdf" }],
      }),
      registry.create({
        workId: "event-2026",
        category: "co_registration",
        title: "รายชื่อผู้ร่วมลงทะเบียน",
        owner: "registration-team",
      }),
      registry.create({
        workId: "event-2026",
        category: "event_required",
        title: "เอกสารใช้ระหว่างงาน",
        status: "pending",
      }),
      registry.create({
        workId: "event-2026",
        category: "meeting_minutes",
        title: "บันทึกการประชุมเตรียมงาน",
      }),
      registry.create({
        workId: "event-2026",
        category: "report",
        title: "รายงานสรุปผล",
        status: "complete",
      }),
    ];

    expect(registry.list({ workId: "event-2026" })).toEqual(documents);
    expect(registry.list({ category: "co_registration" })).toEqual([documents[1]]);
    expect(registry.summarize("event-2026")).toEqual([
      {
        category: "cash_receipt",
        label: DOCUMENT_CATEGORY_LABELS.cash_receipt,
        total: 1,
        missing: 0,
        pending: 0,
        complete: 1,
      },
      {
        category: "co_registration",
        label: DOCUMENT_CATEGORY_LABELS.co_registration,
        total: 1,
        missing: 1,
        pending: 0,
        complete: 0,
      },
      {
        category: "event_required",
        label: DOCUMENT_CATEGORY_LABELS.event_required,
        total: 1,
        missing: 0,
        pending: 1,
        complete: 0,
      },
      {
        category: "meeting_minutes",
        label: DOCUMENT_CATEGORY_LABELS.meeting_minutes,
        total: 1,
        missing: 1,
        pending: 0,
        complete: 0,
      },
      {
        category: "report",
        label: DOCUMENT_CATEGORY_LABELS.report,
        total: 1,
        missing: 0,
        pending: 0,
        complete: 1,
      },
    ]);
  });

  it("updates and deletes documents without leaking mutable references", () => {
    const registry = new WorkDocumentRegistry();
    const created = registry.create({
      workId: "event-2026",
      category: "cash_receipt",
      title: "บิลเงินสด",
      attachments: [{ id: "file-1", name: "receipt.pdf" }],
    });

    created.attachments.push({ id: "mutated", name: "mutated.txt" });

    const updated = registry.update(created.id, {
      status: "complete",
      notes: "ตรวจสอบแล้ว",
    });

    expect(updated).toEqual({
      ...created,
      attachments: [{ id: "file-1", name: "receipt.pdf" }],
      status: "complete",
      notes: "ตรวจสอบแล้ว",
      updatedAt: expect.any(String),
    });
    expect(registry.delete(created.id)).toEqual(updated);
    expect(registry.list()).toEqual([]);
  });

  it("requires a supported document category", () => {
    const registry = new WorkDocumentRegistry();

    expect(() =>
      registry.create({
        workId: "event-2026",
        category: "unsupported" as never,
        title: "ไม่ควรถูกสร้าง",
      }),
    ).toThrow("Unsupported document category 'unsupported'.");
  });
});

describe("N8nDocumentConnector", () => {
  it("posts document events to an n8n webhook", async () => {
    const registry = new WorkDocumentRegistry();
    const document = registry.create({
      workId: "event-2026",
      category: "report",
      title: "รายงานสรุปผล",
      status: "complete",
    });
    const response = new Response(null, { status: 200 });
    const fetchImpl = jest.fn<typeof fetch>().mockResolvedValue(response);
    const connector = new N8nDocumentConnector({
      webhookUrl: "https://n8n.example.test/webhook/work-documents",
      headers: { "x-api-key": "secret" },
      fetchImpl,
    });
    const event = createN8nDocumentEvent("document.created", document);

    await connector.send(event);

    expect(fetchImpl).toHaveBeenCalledWith("https://n8n.example.test/webhook/work-documents", {
      method: "POST",
      headers: {
        "content-type": "application/json",
        "x-api-key": "secret",
      },
      body: JSON.stringify(event),
    });
  });

  it("reports failed n8n webhook responses", async () => {
    const registry = new WorkDocumentRegistry();
    const document = registry.create({
      workId: "event-2026",
      category: "report",
      title: "รายงานสรุปผล",
    });
    const fetchImpl = jest
      .fn<typeof fetch>()
      .mockResolvedValue(new Response(null, { status: 500 }));
    const connector = new N8nDocumentConnector({
      webhookUrl: "https://n8n.example.test/webhook/work-documents",
      fetchImpl,
    });

    await expect(
      connector.send(createN8nDocumentEvent("document.created", document)),
    ).rejects.toThrow("n8n webhook failed with status 500.");
  });
});
