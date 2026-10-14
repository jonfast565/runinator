use strict;
use warnings;
use Runinator;
my $registry=Runinator::Registry->new;
$registry->register('greet',sub {
 my($input,$context)=@_;
 $context->message('Preparing greeting');
 return {message=>'Hello '.$input->string('name')};
});
$registry->run;
