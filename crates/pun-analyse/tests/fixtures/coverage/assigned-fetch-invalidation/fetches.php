<?php

declare(strict_types=1);

namespace AssignedFetchInvalidation;

class Base
{
    /** @return $this */
    public function chained()
    {
        return $this;
    }
}

class Model extends Base
{
    public ?string $name = null;

    public function touch(): void
    {
    }

    /** @return $this */
    public function fluent(): static
    {
        return $this;
    }

    /** @phpstan-impure */
    public function impure(): int
    {
        return 1;
    }

    public function pure(): int
    {
        return 1;
    }

    public function same(): static
    {
        return $this;
    }

    public function chained(): static
    {
        return $this;
    }
}

function afterVoid(Model $model): void
{
    $model->name = 'a';
    $model->touch();
    \PHPStan\dumpType($model->name);
}

function afterThis(Model $model): void
{
    $model->name = 'a';
    $model->fluent();
    \PHPStan\dumpType($model->name);
}

function afterInheritedThis(Model $model): void
{
    $model->name = 'a';
    $model->chained();
    \PHPStan\dumpType($model->name);
}

function afterImpure(Model $model): void
{
    $model->name = 'a';
    $model->impure();
    \PHPStan\dumpType($model->name);
}

function afterPure(Model $model): void
{
    $model->name = 'a';
    $model->pure();
    \PHPStan\dumpType($model->name);
}

function afterStatic(Model $model): void
{
    $model->name = 'a';
    $model->same();
    \PHPStan\dumpType($model->name);
}

function issetKept(Model $model): void
{
    if (isset($model->name)) {
        $model->touch();
        \PHPStan\dumpType($model->name);
    }
}

function unknownMethod(Model $model): void
{
    $model->name = 'a';
    $model->missing();
    \PHPStan\dumpType($model->name);
}

/**
 * @property ?string $title
 */
class Magic extends Base
{
    /** @var array<string, mixed> */
    private array $attributes = [];

    public function __get(string $name): mixed
    {
        return $this->attributes[$name] ?? null;
    }

    public function __set(string $name, mixed $value): void
    {
        $this->attributes[$name] = $value;
    }

    public function touch(): void
    {
    }

    public function pure(): int
    {
        return 1;
    }

    public function chained(): static
    {
        return $this;
    }
}

function magicAfterVoid(Magic $magic): void
{
    $magic->title = 'a';
    $magic->touch();
    \PHPStan\dumpType($magic->title);
}

function magicAfterPure(Magic $magic): void
{
    $magic->title = 'a';
    $magic->pure();
    \PHPStan\dumpType($magic->title);
}

function magicAfterInheritedThis(Magic $magic): void
{
    $magic->title = 'a';
    $magic->chained();
    \PHPStan\dumpType($magic->title);
}

function magicIssetKept(Magic $magic): void
{
    if (isset($magic->title)) {
        $magic->touch();
        \PHPStan\dumpType($magic->title);
    }
}

function magicUnknownMethod(Magic $magic): void
{
    $magic->title = 'a';
    $magic->missing();
    \PHPStan\dumpType($magic->title);
}
