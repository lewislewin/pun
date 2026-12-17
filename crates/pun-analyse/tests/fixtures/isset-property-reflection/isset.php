<?php

namespace IssetReflection;

#[\Attribute]
class Marker
{
}

class Org
{
    public function ok(): bool
    {
        return true;
    }
}

trait RestrictsForOrg
{
    /**
     * @var Org
     */
    protected $org;

    protected function org(): Org
    {
        $this->org ??= new Org();

        return $this->org;
    }
}

trait Audits
{
    use RestrictsForOrg;
}

class Controller
{
    use RestrictsForOrg;
}

class Issuer
{
    use Audits;
}

trait HasAttributes
{
    /**
     * @var array<string, mixed>
     */
    protected $attributes = [];
}

class Entity
{
    use HasAttributes;
}

class NestedConfig extends Entity
{
    /**
     * @return array<string, mixed>
     */
    public function attributes(): array
    {
        return $this->attributes ?? [];
    }
}

abstract class BaseOperation
{
    /**
     * @var mixed
     */
    protected $response;
}

class AddOperation extends BaseOperation
{
    /**
     * @var Org
     */
    #[Marker]
    protected $response;

    public function run(): bool
    {
        return isset($this->response);
    }
}

/**
 * @property Org $basket
 */
trait CancelsItems
{
}

abstract class EventHandler
{
    use CancelsItems;

    protected ?Org $basket = null;

    public function hasBasket(): bool
    {
        return isset($this->basket);
    }
}

class FolioHandler extends EventHandler
{
    public function submitted(): bool
    {
        return isset($this->basket) && $this->basket->ok();
    }
}

class SlotsGenerator
{
    /**
     * @var Org;
     */
    protected $exclude;

    public function excluding(): bool
    {
        return isset($this->exclude);
    }
}
