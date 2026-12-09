# Symfony UX LiveComponent

Private workspace crate: a port of `symfony/ux-live-component` v3.6.0 (`088a2b95`), as installed by
symfony/demo. MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

Each PHP file ported adds a row here; nothing outside this table is
claimed.

| Contract | Source | Evidence |
|---|---|---|
| `LiveResponse`: `remove()`, `downloadUrl()` (the empty URL check), `downloadFile()` (string, `\SplFileInfo`, resource or closure content as a `Content`, the deduced filename and size, the `InvalidArgumentException` texts, the default content type), `isDownloadUrl()`, `isRemove()`. `\SplFileInfo`, `\SplFileObject` and `\SplTempFileObject` are a path (`SplFileInfo`) | `src/LiveResponse.php` | LiveResponseTest (19) |
| `ModelBindingParser`: the `data-model` format (`parent` or `parent:child`, empty and `0` parts skipped, the `InvalidArgumentException` for more colons) | `src/Util/ModelBindingParser.php` | ModelBindingParserTest (2) |
| `DehydratedProps`: props and nested paths by full path, `createFromPropsArray()`, `createFromUpdatedArray()`, the nested path lookups, `calculateUnexpectedNestedPathsForProperty()` | `src/Util/DehydratedProps.php` | DehydratedPropsTest (7) |
| `JsonUtil::encodeObject()` (`{}` for an empty array) and `LiveAttributesCollection` (the `data-live-*` attributes, arrays as JSON in `toArray()`, the `getProps()` `LogicException`) | `src/Util/JsonUtil.php`, `src/Util/LiveAttributesCollection.php` | LiveAttributesCollectionTest (1) |
| `AsLiveComponent`: the constructor (lowercased `method`, the `UnexpectedValueException` texts for `method` and `fetchCredentials`), `serviceConfig()`, `isActionAllowed()` (`LiveAction` and `LiveListener`), the hooks by priority (`preReRenderMethods()`, `postHydrateMethods()`, `preDehydrateMethods()`) and `liveListeners()`, over class metadata (`LiveComponentClass`) in place of reflection. `LiveAction`, `LiveListener`, `PostHydrate`, `PreDehydrate`, `PreReRender` | `src/Attribute/AsLiveComponent.php`, `src/Attribute/LiveAction.php`, `src/Attribute/LiveListener.php`, `src/Attribute/PostHydrate.php`, `src/Attribute/PreDehydrate.php`, `src/Attribute/PreReRender.php` | AsLiveComponentTest (9) |
| `LiveProp`: `IDENTITY`, writable identity and paths, `hydrateMethod()`/`dehydrateMethod()` (`()` trimmed), `calculateFieldName()` (a `method()` field name calls the component), the `with*()` copies, the `InvalidArgumentException` for `useSerializerForHydration` with `hydrateWith` or `dehydrateWith`. `UrlMapping` | `src/Attribute/LiveProp.php`, `src/Metadata/UrlMapping.php` | LivePropTest (7) |
| `LiveResponder`: `emit()`, `emitUp()`, `emitSelf()` (the `event`, `data`, `target`, `componentName` entries), `dispatchBrowserEvent()`, `reset()` | `src/LiveResponder.php` | LiveResponderTest (4) |
| `DeferLiveComponentSubscriber`: on `PostMountEvent` of a live component, the `loading` value (`defer` or `lazy`, falsy values dropped, upstream's `InvalidArgumentException`s), `loading-template` and `loading-tag` moved to the extra metadata; on `PreRenderEvent`, the `@LiveComponent/deferred.html.twig` template with `loadingTemplate`, `loadingTag`, `loading` and `componentTemplate` | `src/EventListener/DeferLiveComponentSubscriber.php` | DeferLiveComponentSubscriberTest, unit (6) |
