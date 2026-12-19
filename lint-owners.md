# Lint rules with no owner yet

This list is data for people. The program's rule list is `src/oxlint-settings.json`; a rule that is not there does not run. Nothing here is a verdict. Oxlint 1.98.0 is the pinned version of the check that made this list.

## Rules of today's Hard Eng set with no Oxlint owner (58)

Each rule is marked "no owner yet". The second column tells why.

| Rule | Why no owner yet |
|---|---|
| `a11y/noSvgWithoutTitle` | JS or TS rule, no Oxlint rule proven to own it |
| `a11y/useGenericFontNames` | language that Oxlint does not read (CSS) |
| `a11y/useSemanticElements` | JS or TS rule, no Oxlint rule proven to own it |
| `complexity/noImportantStyles` | language that Oxlint does not read (CSS) |
| `complexity/noThisInStatic` | JS or TS rule, no Oxlint rule proven to own it |
| `complexity/noUselessContinue` | JS or TS rule, no Oxlint rule proven to own it |
| `complexity/noUselessStringRaw` | JS or TS rule, no Oxlint rule proven to own it |
| `complexity/noUselessThisAlias` | JS or TS rule, no Oxlint rule proven to own it |
| `complexity/noUselessUndefinedInitialization` | JS or TS rule, no Oxlint rule proven to own it |
| `complexity/useOptionalChain` | JS or TS rule, no Oxlint rule proven to own it |
| `complexity/useSimpleNumberKeys` | JS or TS rule, no Oxlint rule proven to own it |
| `correctness/noDuplicateArgumentNames` | language that Oxlint does not read (GraphQL) |
| `correctness/noDuplicateAttributes` | language that Oxlint does not read (HTML/Vue) |
| `correctness/noDuplicateEnumValueNames` | language that Oxlint does not read (GraphQL) |
| `correctness/noDuplicateFieldDefinitionNames` | language that Oxlint does not read (GraphQL) |
| `correctness/noDuplicateInputFieldNames` | language that Oxlint does not read (GraphQL) |
| `correctness/noDuplicateVariableNames` | language that Oxlint does not read (GraphQL) |
| `correctness/noInvalidDirectionInLinearGradient` | language that Oxlint does not read (CSS) |
| `correctness/noInvalidGridAreas` | language that Oxlint does not read (CSS) |
| `correctness/noInvalidPositionAtImportRule` | language that Oxlint does not read (CSS) |
| `correctness/noMissingVarFunction` | language that Oxlint does not read (CSS) |
| `correctness/noStringCaseMismatch` | JS or TS rule, no Oxlint rule proven to own it |
| `correctness/noUnknownFunction` | language that Oxlint does not read (CSS/JSON) |
| `correctness/noUnknownMediaFeatureName` | language that Oxlint does not read (CSS) |
| `correctness/noUnknownProperty` | language that Oxlint does not read (CSS/JSON) |
| `correctness/noUnknownPseudoClass` | language that Oxlint does not read (CSS/JSON) |
| `correctness/noUnknownPseudoElement` | language that Oxlint does not read (CSS/JSON) |
| `correctness/noUnknownTypeSelector` | language that Oxlint does not read (CSS) |
| `correctness/noUnknownUnit` | language that Oxlint does not read (CSS) |
| `correctness/noUnmatchableAnbSelector` | language that Oxlint does not read (CSS) |
| `correctness/noVoidTypeReturn` | JS or TS rule, no Oxlint rule proven to own it |
| `correctness/useGraphqlNamedOperations` | language that Oxlint does not read (GraphQL) |
| `correctness/useLoneAnonymousOperation` | language that Oxlint does not read (GraphQL) |
| `performance/noDynamicNamespaceImportAccess` | JS or TS rule, no Oxlint rule proven to own it |
| `style/noDescendingSpecificity` | language that Oxlint does not read (CSS) |
| `style/useDeprecatedReason` | language that Oxlint does not read (GraphQL) |
| `style/useExportType` | JS or TS rule, no Oxlint rule proven to own it |
| `style/useTemplate` | JS or TS rule, no Oxlint rule proven to own it |
| `suspicious/noBiomeFirstException` | language that Oxlint does not read (JSON) |
| `suspicious/noDeprecatedMediaType` | language that Oxlint does not read (CSS/JSON) |
| `suspicious/noDuplicateAtImportRules` | language that Oxlint does not read (CSS) |
| `suspicious/noDuplicateCustomProperties` | language that Oxlint does not read (CSS) |
| `suspicious/noDuplicateFields` | language that Oxlint does not read (GraphQL) |
| `suspicious/noDuplicateFontNames` | language that Oxlint does not read (CSS) |
| `suspicious/noDuplicateProperties` | language that Oxlint does not read (CSS) |
| `suspicious/noDuplicateSelectorsKeyframeBlock` | language that Oxlint does not read (CSS) |
| `suspicious/noEmptyBlock` | language that Oxlint does not read (CSS) |
| `suspicious/noGlobalIsFinite` | JS or TS rule, no Oxlint rule proven to own it |
| `suspicious/noGlobalIsNan` | JS or TS rule, no Oxlint rule proven to own it |
| `suspicious/noImplicitAnyLet` | JS or TS rule, no Oxlint rule proven to own it |
| `suspicious/noImportantInKeyframe` | language that Oxlint does not read (CSS) |
| `suspicious/noQuickfixBiome` | language that Oxlint does not read (JSON) |
| `suspicious/noRedeclare` | JS or TS rule, no Oxlint rule proven to own it |
| `suspicious/noRedundantUseStrict` | JS or TS rule, no Oxlint rule proven to own it |
| `suspicious/noShorthandPropertyOverrides` | language that Oxlint does not read (CSS) |
| `suspicious/noSuspiciousSemicolonInJsx` | JS or TS rule, no Oxlint rule proven to own it |
| `suspicious/noUnknownAtRules` | language that Oxlint does not read (CSS/JSON) |
| `suspicious/useBiomeIgnoreFolder` | language that Oxlint does not read (JSON) |

## Oxlint forms left out on purpose (7)

The extra scope of each form is a different fault, or it gives false hits. The reason is never the count. Their rules stay "no owner yet" above.

| Oxlint rule | Why it is left out |
|---|---|
| `unicorn/no-useless-undefined` | broader than the Biome rule; many hits where Biome has none |
| `eslint/no-redeclare` | flags a TypeScript type and a value with one name |
| `unicorn/new-for-builtins` | flags `Array(n)` without `new`, a different fault |
| `jsx_a11y/prefer-tag-over-role` | broader than the Biome rule; hits where Biome has none |
| `eslint/prefer-template` | broader than the Biome rule; hits where Biome has none |
| `eslint/no-script-url` | hits only in test strings; `react/jsx-no-script-url` replaces it |
| `unicorn/prefer-number-properties` | flags `parseFloat`, a different fault |

## Oxlint rules left out because the program has no print-only level (20)

Each of these comes only from a Biome rule at info level, which prints and does not block today. A rule in the program's list blocks, so these are not in it.

- `no-array-constructor`
- `no-extra-boolean-cast`
- `no-extra-label`
- `no-lone-blocks`
- `no-unneeded-ternary`
- `no-useless-catch`
- `no-useless-computed-key`
- `no-useless-constructor`
- `no-useless-rename`
- `prefer-exponentiation-operator`
- `radix`
- `react/jsx-no-useless-fragment`
- `typescript/no-unnecessary-type-constraint`
- `typescript/no-useless-empty-export`
- `typescript/prefer-function-type`
- `unicorn/no-useless-switch-case`
- `unicorn/prefer-array-flat`
- `unicorn/prefer-array-flat-map`
- `unicorn/prefer-array-index-of`
- `unicorn/prefer-node-protocol`

## Rules whose fault the switch-off scan owns

One owner for each fault. The scan refuses focused and skipped tests and TypeScript comment marks, so these stay out of the lint list:

- `jest/no-focused-tests`
- `typescript/prefer-ts-expect-error`
- `typescript/ban-ts-comment`

`no-undef-init` does not exist in Oxlint 1.98.0: the tool refuses the name.

## Domain rules: an open point (66)

A domain rule applies when a package depends on a library. Oxlint has no dependency switch, and a rule such as `react/rules-of-hooks` gave false hits on a test tool's `use()` call. No domain rule is in the program's list. The program would have to add a block of rules when a project depends on the library.

Domain rules with an Oxlint form (Biome rule, domain, Oxlint rule):

| Biome rule | Domain | Oxlint rule |
|---|---|---|
| `correctness/noChildrenProp` | react | `react/no-children-prop` |
| `correctness/noJsxNamespace` | react | `react/no-namespace` |
| `correctness/noRenderReturnValue` | react | `react/no-render-return-value` |
| `correctness/useExhaustiveDependencies` | react, next | `react/exhaustive-deps` |
| `correctness/useHookAtTopLevel` | react, next | `react/rules-of-hooks` |
| `correctness/useInlineScriptId` | next | `nextjs/inline-script-id` |
| `correctness/useJsxKeyInIterable` | react, qwik | `react/jsx-key` |
| `performance/noImgElement` | next | `nextjs/no-img-element` |
| `performance/noUnwantedPolyfillio` | next | `nextjs/no-unwanted-polyfillio` |
| `performance/useGoogleFontPreconnect` | next | `nextjs/google-font-preconnect` |
| `security/noDangerouslySetInnerHtml` | react | `react/no-danger` |
| `security/noDangerouslySetInnerHtmlWithChildren` | react | `react/no-danger-with-children` |
| `style/noHeadElement` | next | `nextjs/no-head-element` |
| `suspicious/noArrayIndexKey` | react | `react/no-array-index-key` |
| `suspicious/noDuplicateTestHooks` | test | `jest/no-duplicate-hooks` |
| `suspicious/noIdenticalTestTitle` | test | `jest/no-identical-title` |
| `suspicious/noReactStringRefs` | react | `react/no-string-refs` |

Domain rules with no Oxlint owner:

| Biome rule | Domain |
|---|---|
| `correctness/noComponentHookFactories` | react |
| `correctness/noPlaywrightMissingAwait` | playwright |
| `correctness/noPrivateImports` | project |
| `correctness/noQwikUseVisibleTask` | qwik |
| `correctness/noReactNativeRawText` | reactNative |
| `correctness/noVueDataObjectDeclaration` | vue |
| `correctness/noVueDuplicateKeys` | vue |
| `correctness/noVueImportCompilerMacros` | vue |
| `correctness/noVueRefAsOperand` | vue |
| `correctness/noVueReservedKeys` | vue |
| `correctness/noVueReservedProps` | vue |
| `correctness/noVueVIfWithVFor` | vue |
| `correctness/noVueVOnNumberValues` | vue |
| `correctness/useImageSize` | qwik |
| `correctness/usePlaywrightValidDescribeCallback` | playwright |
| `correctness/useQwikClasslist` | qwik |
| `correctness/useQwikLoaderLocation` | qwik |
| `correctness/useQwikMethodUsage` | qwik |
| `correctness/useQwikValidLexicalScope` | qwik |
| `correctness/useReactAsyncServerFunction` | react |
| `correctness/useReactNativePlatformComponents` | reactNative |
| `correctness/useVueVForKey` | vue |
| `correctness/useVueValidTemplateRoot` | vue |
| `correctness/useVueValidVBind` | vue |
| `correctness/useVueValidVCloak` | vue |
| `correctness/useVueValidVElse` | vue |
| `correctness/useVueValidVElseIf` | vue |
| `correctness/useVueValidVFor` | vue |
| `correctness/useVueValidVHtml` | vue |
| `correctness/useVueValidVIf` | vue |
| `correctness/useVueValidVOn` | vue |
| `correctness/useVueValidVOnce` | vue |
| `correctness/useVueValidVPre` | vue |
| `correctness/useVueValidVText` | vue |
| `style/useVueConsistentVBindStyle` | vue |
| `style/useVueConsistentVOnStyle` | vue |
| `style/useVueHyphenatedAttributes` | vue |
| `style/useVueMultiWordComponentNames` | vue |
| `style/useVueNextTickPromise` | vue |
| `suspicious/noDocumentImportInPage` | next |
| `suspicious/noDrizzleDeleteWithoutWhere` | drizzle |
| `suspicious/noDrizzleUpdateWithoutWhere` | drizzle |
| `suspicious/noExportsInTest` | test |
| `suspicious/noHeadImportInDocument` | next |
| `suspicious/noReactNativeDeepImports` | reactNative |
| `suspicious/noReactSpecificProps` | solid, qwik |
| `suspicious/noUndeclaredEnvVars` | turborepo |
| `suspicious/noVueArrowFuncInWatch` | vue |
| `suspicious/useScopedStyles` | vue |

## New rules that need an admission record (47)

Oxlint rules that today's Hard Eng does not have. None is in the list. Each needs an admission record before it joins. A mark on a rule says it needs type data: Oxlint 1.98.0 cannot run it with the pinned tools.

- `eslint/no-caller`
- `eslint/no-constant-binary-expression`
- `eslint/no-extend-native`
- `eslint/no-implied-eval`
- `eslint/no-invalid-regexp`
- `eslint/no-unassigned-vars`
- `eslint/no-unexpected-multiline`
- `eslint/no-unused-expressions`
- `oxc/bad-char-at-comparison`
- `oxc/bad-match-all-arg`
- `oxc/bad-replace-all-arg`
- `oxc/const-comparisons`
- `oxc/missing-throw`
- `oxc/number-arg-out-of-range`
- `oxc/uninvoked-array-callback`
- `typescript/await-thenable` (needs type data)
- `typescript/consistent-return` (needs type data)
- `typescript/no-array-delete` (needs type data)
- `typescript/no-base-to-string` (needs type data)
- `typescript/no-duplicate-type-constituents` (needs type data)
- `typescript/no-floating-promises` (needs type data)
- `typescript/no-for-in-array` (needs type data)
- `typescript/no-generated-empty-object-type` (needs type data)
- `typescript/no-implied-eval` (needs type data)
- `typescript/no-meaningless-void-operator` (needs type data)
- `typescript/no-misused-spread` (needs type data)
- `typescript/no-redundant-type-constituents` (needs type data)
- `typescript/no-unnecessary-boolean-literal-compare` (needs type data)
- `typescript/no-unnecessary-template-expression` (needs type data)
- `typescript/no-unnecessary-type-arguments` (needs type data)
- `typescript/no-unnecessary-type-assertion` (needs type data)
- `typescript/no-unnecessary-type-conversion` (needs type data)
- `typescript/no-unnecessary-type-parameters` (needs type data)
- `typescript/no-unsafe-class-instance-assignment` (needs type data)
- `typescript/no-unsafe-enum-assignment` (needs type data)
- `typescript/no-unsafe-enum-comparison` (needs type data)
- `typescript/no-unsafe-unary-minus` (needs type data)
- `typescript/no-useless-default-assignment` (needs type data)
- `typescript/require-array-sort-compare` (needs type data)
- `typescript/restrict-template-expressions` (needs type data)
- `typescript/unbound-method` (needs type data)
- `unicorn/no-accessor-recursion`
- `unicorn/no-await-in-promise-methods`
- `unicorn/no-instanceof-builtins`
- `unicorn/no-invalid-fetch-options`
- `unicorn/no-invalid-remove-event-listener`
- `unicorn/require-post-message-target-origin`
