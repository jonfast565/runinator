import { defaultApi, type ExpressionApi } from "../api/ports/expression";

import type { AppService } from "./app";

export function createExpressionService(app: AppService, api: ExpressionApi = defaultApi) {
  return {
    evaluate(source: string, context: unknown) {
      return app.runOperation("Evaluating expression", () =>
        api.evaluateExpression(source, context),
      );
    },
    evaluateSilent(source: string, context: unknown) {
      return api.evaluateExpression(source, context);
    },
  };
}

export type ExpressionService = ReturnType<typeof createExpressionService>;
