<?php

namespace PunDocumentBuilderMixins;

use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Model;
use function PHPStan\Testing\assertType;

/**
 * @template TModel of Model
 * @extends Builder<TModel>
 */
class DocumentBuilder extends Builder
{
}

/** @mixin DocumentBuilder */
trait Document
{
}

class Note extends Model
{
    use Document;
}

function read(Note $note): void
{
    assertType('array', $note->scopes);
    assertType('array<string>', $note->passthru);
}
