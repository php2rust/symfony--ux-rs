<?php
// The fixture classes the ORM maps or creates (entities, embeddables,
// DTOs), in the format of php2rust-doctrine-orm's model recorder: each
// class's kind, flags, parent and interfaces, its declared properties and
// methods, an enum's cases and its mapping attributes.
// symfony_doctrine_bridge::test::recorded_classes::declare() declares them
// on the Rust side. The same description as symfony--symfony-rs's
// oracle/recorders/doctrine_bridge_fixtures.php. Needs lib/typed.php.

use Doctrine\ORM\Mapping\MappingAttribute;

/** Mapping attributes as [class, typed public properties]. */
function orm_attributes(array $reflectionAttributes): array
{
    $out = [];
    foreach ($reflectionAttributes as $attribute) {
        $name = $attribute->getName();
        if (! is_subclass_of($name, MappingAttribute::class)) {
            continue;
        }

        $instance = $attribute->newInstance();
        if (str_starts_with($name, 'Doctrine\\ORM\\Mapping\\')) {
            $out[] = typed_value($instance);
            continue;
        }

        // A mapping attribute the application declares.
        $flags = (new ReflectionClass($name))->getAttributes(Attribute::class)[0]->newInstance()->flags;
        $out[] = ['custom', $name, ($flags & Attribute::IS_REPEATABLE) > 0, typed_value($instance)];
    }

    return $out;
}

function orm_type_of(?ReflectionType $type): ?array
{
    if ($type === null) {
        return null;
    }

    $name = $type instanceof ReflectionNamedType ? $type->getName() : (string) $type;

    return [$name, $type->allowsNull()];
}

function orm_describe(ReflectionClass $class): array
{
    $kind = match (true) {
        $class->isEnum() => 'enum',
        $class->isInterface() => 'interface',
        $class->isTrait() => 'trait',
        default => 'class',
    };

    $properties = [];
    $defaults   = $class->getDefaultProperties();
    foreach ($class->getProperties() as $property) {
        if ($property->class !== $class->name || $kind === 'enum') {
            continue;
        }

        $properties[] = [
            'name' => $property->name,
            'visibility' => $property->isPrivate() ? 'private' : ($property->isProtected() ? 'protected' : 'public'),
            'static' => $property->isStatic(),
            'readonly' => $property->isReadOnly(),
            'type' => orm_type_of($property->getType()),
            'default' => $property->hasDefaultValue()
                ? typed_value($property->isStatic() ? $property->getValue() : $defaults[$property->name] ?? null)
                : null,
            'attributes' => orm_attributes($property->getAttributes()),
        ];
    }

    $methods = [];
    foreach ($class->getMethods() as $method) {
        if ($method->class !== $class->name) {
            continue;
        }

        $methods[] = [
            'name' => $method->name,
            'visibility' => $method->isPrivate() ? 'private' : ($method->isProtected() ? 'protected' : 'public'),
            'static' => $method->isStatic(),
            'required' => $method->getNumberOfRequiredParameters(),
            'attributes' => orm_attributes($method->getAttributes()),
        ];
    }

    $parent = $class->getParentClass();
    $own    = $class->getInterfaceNames();
    if ($parent !== false) {
        $own = array_values(array_diff($own, $parent->getInterfaceNames()));
    }

    return [
        'name' => $class->name,
        'kind' => $kind,
        'abstract' => $kind === 'class' && $class->isAbstract(),
        'final' => $class->isFinal(),
        'parent' => $parent === false ? null : $parent->name,
        'interfaces' => $own,
        'properties' => $properties,
        'methods' => $methods,
        'cases' => $kind === 'enum' ? array_map(typed_value(...), $class->name::cases()) : [],
        'attributes' => orm_attributes($class->getAttributes()),
    ];
}

/** describe() of the classes, parents and interfaces first. */
function describe_ordered(array $names): array
{
    $described = [];
    foreach ($names as $name) {
        $described[$name] = orm_describe(new ReflectionClass($name));
    }

    $ordered = [];
    $visit = static function (string $name) use (&$visit, &$ordered, $described): void {
        if (isset($ordered[$name]) || !isset($described[$name])) {
            return;
        }
        $class = new ReflectionClass($name);
        if (false !== $class->getParentClass()) {
            $visit($class->getParentClass()->name);
        }
        foreach ($class->getInterfaceNames() as $interface) {
            $visit($interface);
        }
        $ordered[$name] = $described[$name];
    };
    foreach (array_keys($described) as $name) {
        $visit($name);
    }

    return array_values($ordered);
}
