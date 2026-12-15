<?php

namespace PestDatasets;

use PHPUnit\Framework\TestCase;

abstract class Base extends TestCase
{
    public string $label = 'x';

    public function check(): void {}
}

uses(Base::class);

test('rows', function (string $value): void {
    $this->check();
})->with([
    'arrow' => [fn (): string => $this->label],
    'closure' => [function (): int {
        return $this->missing();
    }],
    'static' => [static fn (): string => $this->label],
    'nested' => [[fn (): int => $this->deeper()]],
]);

test('direct', function (): void {
    $this->check();
})->with(fn (): array => [$this->direct()]);

it('chained', function (): void {
    $this->check();
})->group('g')->with([fn (): int => $this->chained()]);

describe('inner', function (): void {
    test('inside', function (): void {
        $this->check();
    })->with([fn (): int => $this->described()]);
});

test('plain', function (string $value): void {
    $this->check();
})->with(['a', 'b']);

$outside = [fn (): string => $this->label];
