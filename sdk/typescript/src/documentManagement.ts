export const DOCUMENT_CATEGORIES = [
  "cash_receipt",
  "co_registration",
  "event_required",
  "meeting_minutes",
  "report",
] as const;

export type DocumentCategory = (typeof DOCUMENT_CATEGORIES)[number];

export const DOCUMENT_CATEGORY_LABELS: Record<DocumentCategory, string> = {
  cash_receipt: "บิลเงินสด",
  co_registration: "เอกสารการร่วมลงทะเบียน",
  event_required: "เอกสารที่ต้องใช้ระหว่างงาน",
  meeting_minutes: "เอกสารบันทึกการประชุม",
  report: "เอกสาร Report",
};

export const DOCUMENT_STATUSES = ["missing", "pending", "complete"] as const;

export type DocumentStatus = (typeof DOCUMENT_STATUSES)[number];

export type WorkDocumentAttachment = {
  id: string;
  name: string;
  url?: string;
  path?: string;
  mimeType?: string;
};

export type WorkDocument = {
  id: string;
  workId: string;
  category: DocumentCategory;
  title: string;
  status: DocumentStatus;
  attachments: WorkDocumentAttachment[];
  notes?: string;
  owner?: string;
  createdAt: string;
  updatedAt: string;
  metadata?: Record<string, string | number | boolean>;
};

export type CreateWorkDocumentInput = {
  id?: string;
  workId: string;
  category: DocumentCategory;
  title: string;
  status?: DocumentStatus;
  attachments?: WorkDocumentAttachment[];
  notes?: string;
  owner?: string;
  metadata?: Record<string, string | number | boolean>;
};

export type UpdateWorkDocumentInput = Partial<
  Omit<WorkDocument, "id" | "workId" | "createdAt" | "updatedAt">
>;

export type ListWorkDocumentsFilter = {
  workId?: string;
  category?: DocumentCategory;
  status?: DocumentStatus;
  owner?: string;
};

export type DocumentCategorySummary = {
  category: DocumentCategory;
  label: string;
  total: number;
  missing: number;
  pending: number;
  complete: number;
};

export type N8nDocumentEventType = "document.created" | "document.updated" | "document.deleted";

export type N8nDocumentEvent = {
  type: N8nDocumentEventType;
  document: WorkDocument;
  occurredAt: string;
};

export type N8nWebhookOptions = {
  webhookUrl: string;
  headers?: Record<string, string>;
  fetchImpl?: typeof fetch;
};

export class WorkDocumentRegistry {
  private documents = new Map<string, WorkDocument>();
  private idSequence = 0;

  constructor(initialDocuments: WorkDocument[] = []) {
    for (const document of initialDocuments) {
      this.assertValidDocument(document);
      this.documents.set(document.id, { ...document, attachments: [...document.attachments] });
    }
  }

  create(input: CreateWorkDocumentInput): WorkDocument {
    this.assertValidCategory(input.category);
    this.assertNotBlank(input.workId, "workId");
    this.assertNotBlank(input.title, "title");

    const now = new Date().toISOString();
    const document: WorkDocument = {
      id: input.id ?? this.nextId(),
      workId: input.workId,
      category: input.category,
      title: input.title,
      status: input.status ?? (input.attachments?.length ? "pending" : "missing"),
      attachments: input.attachments ? [...input.attachments] : [],
      notes: input.notes,
      owner: input.owner,
      createdAt: now,
      updatedAt: now,
      metadata: input.metadata ? { ...input.metadata } : undefined,
    };

    this.assertValidDocument(document);

    if (this.documents.has(document.id)) {
      throw new Error(`Document with id '${document.id}' already exists.`);
    }

    this.documents.set(document.id, document);
    return this.cloneDocument(document);
  }

  update(id: string, input: UpdateWorkDocumentInput): WorkDocument {
    const existing = this.documents.get(id);
    if (!existing) {
      throw new Error(`Document with id '${id}' was not found.`);
    }

    if (input.category) {
      this.assertValidCategory(input.category);
    }

    if (input.title !== undefined) {
      this.assertNotBlank(input.title, "title");
    }

    const updated: WorkDocument = {
      ...existing,
      ...input,
      attachments: input.attachments ? [...input.attachments] : existing.attachments,
      metadata: input.metadata ? { ...input.metadata } : existing.metadata,
      updatedAt: new Date().toISOString(),
    };

    this.assertValidDocument(updated);
    this.documents.set(id, updated);
    return this.cloneDocument(updated);
  }

  delete(id: string): WorkDocument {
    const existing = this.documents.get(id);
    if (!existing) {
      throw new Error(`Document with id '${id}' was not found.`);
    }

    this.documents.delete(id);
    return this.cloneDocument(existing);
  }

  list(filter: ListWorkDocumentsFilter = {}): WorkDocument[] {
    return [...this.documents.values()]
      .filter((document) => this.matchesFilter(document, filter))
      .map((document) => this.cloneDocument(document));
  }

  summarize(workId?: string): DocumentCategorySummary[] {
    return DOCUMENT_CATEGORIES.map((category) => {
      const documents = this.list({ workId, category });
      return {
        category,
        label: DOCUMENT_CATEGORY_LABELS[category],
        total: documents.length,
        missing: documents.filter((document) => document.status === "missing").length,
        pending: documents.filter((document) => document.status === "pending").length,
        complete: documents.filter((document) => document.status === "complete").length,
      };
    });
  }

  private nextId(): string {
    this.idSequence += 1;
    return `work-doc-${this.idSequence}`;
  }

  private matchesFilter(document: WorkDocument, filter: ListWorkDocumentsFilter): boolean {
    return (
      (filter.workId === undefined || document.workId === filter.workId) &&
      (filter.category === undefined || document.category === filter.category) &&
      (filter.status === undefined || document.status === filter.status) &&
      (filter.owner === undefined || document.owner === filter.owner)
    );
  }

  private cloneDocument(document: WorkDocument): WorkDocument {
    return {
      ...document,
      attachments: document.attachments.map((attachment) => ({ ...attachment })),
      metadata: document.metadata ? { ...document.metadata } : undefined,
    };
  }

  private assertValidDocument(document: WorkDocument): void {
    this.assertNotBlank(document.id, "id");
    this.assertNotBlank(document.workId, "workId");
    this.assertNotBlank(document.title, "title");
    this.assertValidCategory(document.category);

    if (!DOCUMENT_STATUSES.includes(document.status)) {
      throw new Error(`Unsupported document status '${document.status}'.`);
    }
  }

  private assertValidCategory(category: DocumentCategory): void {
    if (!DOCUMENT_CATEGORIES.includes(category)) {
      throw new Error(`Unsupported document category '${category}'.`);
    }
  }

  private assertNotBlank(value: string, fieldName: string): void {
    if (!value.trim()) {
      throw new Error(`Document ${fieldName} is required.`);
    }
  }
}

export class N8nDocumentConnector {
  private webhookUrl: string;
  private headers: Record<string, string>;
  private fetchImpl: typeof fetch;

  constructor(options: N8nWebhookOptions) {
    this.webhookUrl = options.webhookUrl;
    this.headers = options.headers ?? {};
    this.fetchImpl = options.fetchImpl ?? fetch;
    this.assertWebhookUrl(options.webhookUrl);
  }

  async send(event: N8nDocumentEvent): Promise<void> {
    const response = await this.fetchImpl(this.webhookUrl, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        ...this.headers,
      },
      body: JSON.stringify(event),
    });

    if (!response.ok) {
      throw new Error(`n8n webhook failed with status ${response.status}.`);
    }
  }

  private assertWebhookUrl(webhookUrl: string): void {
    const url = new URL(webhookUrl);
    if (url.protocol !== "https:" && url.protocol !== "http:") {
      throw new Error("n8n webhook URL must use http or https.");
    }
  }
}

export function createN8nDocumentEvent(
  type: N8nDocumentEventType,
  document: WorkDocument,
): N8nDocumentEvent {
  return {
    type,
    document,
    occurredAt: new Date().toISOString(),
  };
}
