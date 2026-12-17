<?php

namespace PestTestCalls;

\PHPStan\dumpType(it('expects')->expect(1));
\PHPStan\dumpType(it('ands')->and('a'));
\PHPStan\dumpType(it('groups')->group('a'));
it('misses')->nothing();
