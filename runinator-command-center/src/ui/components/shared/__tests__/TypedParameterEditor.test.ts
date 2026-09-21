import { describe, expect, it } from "vitest";
import { createSSRApp, h } from "vue";
import { renderToString } from "vue/server-renderer";
import { createPinia } from "pinia";
import TypedParameterEditor from "../TypedParameterEditor.vue";
import TypedValueEditor from "../TypedValueEditor.vue";
import type { ActionParameterMetadata } from "../../../../core/domain/models";
import { isWorkflowExpressionValue } from "../../../../ui/adapters/codemirror/workflow-expression-completion";

describe("TypedParameterEditor", () => {
  it("renders foreign do source in a language-aware code editor", async () => {
    const app = createSSRApp({
      render: () =>
        h(TypedParameterEditor, {
          modelValue: {
            language: "csharp",
            source: "public static class Foreign {}",
          },
          parameters: [
            enumParameter("language", "Language", ["python", "csharp"]),
            stringParameter("source", "Source"),
          ],
        }),
    });
    app.use(createPinia());

    const html = await renderToString(app);

    expect(html).toContain("editor-shell--tall");
    expect(html).toContain("enum-editor");
    expect(html).toContain("csharp");
    expect(html).not.toContain('value="public static class Foreign {}"');
  });

  it("renders a direct REXRAP-lowered expression value as an expression editor", async () => {
    const app = createSSRApp({
      render: () =>
        h(TypedValueEditor, {
          modelValue: { $concat: ["ticket ", { $ref: { params: ["ticket_id"] } }] },
          ty: { type: "string" },
        }),
    });

    const html = await renderToString(app);

    expect(html).toContain("expression-editor-shell");
  });

  it("renders nested struct, map, and union workflow input controls without JSON fallback", async () => {
    const app = createSSRApp({
      render: () =>
        h(TypedParameterEditor, {
          modelValue: {
            workflow_input: {
              target: "prod",
              environments: {
                prod: { url: "https://example.test", retries: 2 },
              },
              strategy: { manual: true },
            },
          },
          parameters: [nestedWorkflowInputParameter()],
        }),
    });
    app.use(createPinia());

    const html = await renderToString(app);

    expect(html).toContain("workflow_input");
    expect(html).toContain("environments");
    expect(html).toContain("strategy");
    expect(html).toContain("Add Entry");
    expect(html).toContain("manual");
    expect(html).not.toContain("json-editor-shell");
  });

  it("surfaces an existing REXRAP-lowered expression as an expression editor on first render", async () => {
    const modelValue = {
      summary: { $concat: ["ticket ", { $ref: { params: ["ticket_id"] } }] },
    };
    expect(isWorkflowExpressionValue(modelValue.summary)).toBe(true);
    const app = createSSRApp({
      render: () =>
        h(TypedParameterEditor, {
          modelValue,
          parameters: [
            {
              name: "summary",
              label: "Summary",
              description: null,
              required: true,
              secret: false,
              type: { type: "string" },
            } satisfies ActionParameterMetadata,
          ],
        }),
    });
    app.use(createPinia());

    const html = await renderToString(app);

    expect(html).toContain("expression-editor-shell");
    expect(html).toContain("Expression");
    expect(html).not.toContain("placeholder");
  });

  it("renders an enum type as a select of its allowed values, not a JSON editor", async () => {
    const app = createSSRApp({
      render: () =>
        h(TypedValueEditor, {
          modelValue: "all",
          ty: { type: "enum", values: ["all", "any", "first_success"] },
        }),
    });

    const html = await renderToString(app);

    expect(html).toContain("enum-editor");
    expect(html).toContain("Select value");
    expect(html).toContain("first_success");
    expect(html).not.toContain("json-editor-shell");
  });

  it("renders numeric ranges as bounded number inputs, not JSON editors", async () => {
    const app = createSSRApp({
      render: () =>
        h(TypedValueEditor, {
          modelValue: 512,
          ty: {
            type: "range",
            base: { type: "integer" },
            min: 1,
            max: 4096,
          },
        }),
    });

    const html = await renderToString(app);

    expect(html).toContain('type="number"');
    expect(html).toContain('min="1"');
    expect(html).toContain('max="4096"');
    expect(html).not.toContain("json-editor-shell");
  });

  it("uses the expression-aware value editor for generic REXRAP object literals", async () => {
    const app = createSSRApp({
      render: () =>
        h(TypedParameterEditor, {
          modelValue: {
            payload: { message: { $to_string: { $ref: { prev: ["count"] } } } },
          },
          parameters: [
            {
              name: "payload",
              label: "Payload",
              description: null,
              required: false,
              secret: false,
              type: { type: "any" },
            } satisfies ActionParameterMetadata,
          ],
        }),
    });
    app.use(createPinia());

    const html = await renderToString(app);

    expect(html).toContain("expression-editor-shell");
    expect(html).toContain("Value");
    expect(html).not.toContain("json-editor-shell");
  });
});

function stringParameter(name: string, label: string): ActionParameterMetadata {
  return {
    name,
    label,
    description: null,
    required: true,
    secret: false,
    type: { type: "string" },
  };
}

function enumParameter(
  name: string,
  label: string,
  values: string[],
): ActionParameterMetadata {
  return {
    name,
    label,
    description: null,
    required: true,
    secret: false,
    type: { type: "enum", values },
  };
}

function nestedWorkflowInputParameter(): ActionParameterMetadata {
  return {
    name: "workflow_input",
    label: "Workflow Input",
    description: null,
    required: true,
    secret: false,
    type: {
      type: "struct",
      fields: {
        target: { required: true, ty: { type: "string" } },
        environments: {
          required: true,
          ty: {
            type: "map",
            values: {
              type: "struct",
              fields: {
                url: { required: true, ty: { type: "string" } },
                retries: { required: false, ty: { type: "integer" } },
              },
            },
          },
        },
        strategy: {
          required: true,
          ty: {
            type: "union",
            variants: [
              { type: "string" },
              {
                type: "struct",
                fields: {
                  manual: { required: true, ty: { type: "boolean" } },
                },
              },
            ],
          },
        },
      },
    },
  };
}
